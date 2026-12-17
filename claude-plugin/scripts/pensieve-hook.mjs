// Pensieve 떠올리기 훅. Bash 가 실패하거나 출력에 오류 모양이 있으면 명령과 오류 글을 가려 donote 에 보내고,
// 맞는 기억의 제목을 맥락에 넣는다. 대화가 압축된 뒤에는 시작 묶음을 다시 싣는다.
// 어떤 경우에도 명령 결과와 세션을 바꾸지 않도록 항상 0 으로 끝나고, 실패하면 아무것도 내지 않는다.
import { createHash } from 'node:crypto';
import { statSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';

const DEFAULT_URL = 'https://donote.sudosoon.org';
const TIMEOUT_MS = 2000;
const CMD_MAX = 4000;
const OUT_HALF = 4000;
const PAUSE_MS = 10 * 60 * 1000;
const PAUSE_FILE = join(tmpdir(), 'pensieve-hook-pause');

// 성공으로 끝난 명령의 출력에서 오류로 볼 모양. 서버도 같은 것을 다시 본다
const TRIGGER =
  /(HTTP [45]\d\d|"status":\s*"?[45]\d\d|\(HTTP [45]|GraphQL:|Permission denied|command not found|No such file or directory|^fatal:|^error(\[|:)|^ERROR\b|Traceback \(most recent|panicked at|Could not resolve|net::ERR_|\bERR_[A-Z_]{4,}|Connection refused|EACCES|ENOENT|ECONNREFUSED|Segmentation fault|^Killed)/m;

const SECRETS = [
  [/-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?(-----END [A-Z0-9 ]*PRIVATE KEY-----|$)/g, '***'],
  [/\b(sk-[A-Za-z0-9_-]{20,}|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|glpat-[A-Za-z0-9_-]{20,}|xox[abprs]-[A-Za-z0-9-]{10,}|AIza[0-9A-Za-z_-]{30,}|dn_[0-9A-Za-z]{30,})/g, '***'],
  [/\b(AKIA|ASIA)[0-9A-Z]{16}\b/g, '***'],
  [/\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}/g, '***'],
  [/\b(Bearer|Basic|Token)\s+[A-Za-z0-9._~+/=-]{8,}/gi, '$1 ***'],
  [/(\w+:\/\/)[^/\s:@]+:[^@\s]+@/g, '$1***@'],
  [/\b([A-Za-z0-9_]*(?:TOKEN|SECRET|PASSWORD|PASSWD|PASS|API_?KEY|PRIVATE_?KEY|ACCESS_?KEY|CREDENTIALS?)[A-Za-z0-9_]*)(\s*[=:]\s*)("[^"]*"|'[^']*'|\S+)/gi, '$1$2***'],
  [/(--?(?:password|passwd|token|secret|api-?key|key)[= ])("[^"]*"|'[^']*'|\S+)/gi, '$1***'],
  [/((?:^|\s)-u\s*|--user[= ])("[^"]*"|'[^']*'|[^\s:]+:\S+)/g, '$1***'],
  [/\b((?:X-)?[A-Za-z-]*(?:Api-?Key|Auth[A-Za-z-]*|Token|Secret|Cookie)\s*:\s*)("[^"]*"|'[^']*'|[^\s"']+)/gi, '$1***'],
  [/(\s-p)(?!\s)("[^"]*"|'[^']*'|\S+)/g, '$1***'],
  [/\b\d{6}-[1-4]\d{6}\b/g, '***'],
  [/[A-Za-z0-9+/_-]{40,}={0,2}/g, '***'],
];

export function mask(s) {
  let out = String(s ?? '');
  for (const [re, to] of SECRETS) out = out.replace(re, to);
  return out;
}

function clip(s, max) {
  return s.length <= max * 2 ? s : `${s.slice(0, max)}\n...\n${s.slice(-max)}`;
}

function paused() {
  try {
    return Date.now() - statSync(PAUSE_FILE).mtimeMs < PAUSE_MS;
  } catch {
    return false;
  }
}

function pause() {
  try {
    writeFileSync(PAUSE_FILE, '');
  } catch {
    // 쉬기를 남기지 못해도 다음 호출이 다시 실패할 뿐이다
  }
}

/** 훅 입력에서 보낼 것만 가려서 고른다. 보낼 것이 없으면 null */
export function payload(input) {
  const event = input.hook_event_name;
  const session = createHash('sha256').update(String(input.session_id ?? '')).digest('hex').slice(0, 32);
  if (event === 'SessionStart') {
    if (input.source !== 'compact') return null;
    const home = homedir();
    let cwd = String(input.cwd ?? '');
    if (home && (cwd === home || cwd.startsWith(home + '/') || cwd.startsWith(home + '\\'))) cwd = '~' + cwd.slice(home.length).replaceAll('\\', '/');
    return { hook_event_name: event, session_id: session, source: 'compact', cwd };
  }
  if (input.tool_name !== 'Bash') return null;
  const command = clip(mask(input.tool_input?.command), CMD_MAX);
  if (event === 'PostToolUseFailure') {
    if (input.is_interrupt) return null;
    return { hook_event_name: event, session_id: session, tool_name: 'Bash', tool_input: { command }, error: clip(mask(input.error), OUT_HALF) };
  }
  if (event === 'PostToolUse') {
    const r = input.tool_response ?? {};
    const stdout = String(r.stdout ?? '');
    const stderr = String(r.stderr ?? '');
    if (!TRIGGER.test(stdout) && !TRIGGER.test(stderr)) return null;
    return { hook_event_name: event, session_id: session, tool_name: 'Bash', tool_input: { command }, tool_response: { stdout: clip(mask(stdout), OUT_HALF), stderr: clip(mask(stderr), OUT_HALF) } };
  }
  return null;
}

async function readStdin() {
  let s = '';
  for await (const chunk of process.stdin) s += chunk;
  return s;
}

async function main() {
  const key = process.env.CLAUDE_PLUGIN_OPTION_KEY || process.env.DONOTE_HOOK_KEY;
  if (!key || paused()) return;
  const body = payload(JSON.parse(await readStdin()));
  if (!body) return;
  const base = (process.env.CLAUDE_PLUGIN_OPTION_URL || process.env.DONOTE_URL || DEFAULT_URL).replace(/\/+$/, '');
  const res = await fetch(`${base}/api/mcp/hook`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', authorization: `Bearer ${key}` },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (res.status === 401 || res.status === 403) {
    pause();
    return;
  }
  if (!res.ok) return;
  const out = await res.json();
  if (out && out.hookSpecificOutput) process.stdout.write(JSON.stringify(out));
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replaceAll('\\', '/').split('/').pop())) {
  main()
    .catch(() => {})
    .finally(() => process.exit(0));
}
