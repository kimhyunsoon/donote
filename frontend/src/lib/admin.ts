import { confirm } from '../stores/confirm.svelte';
import { session } from '../stores/session.svelte';
import { toast } from '../stores/toast.svelte';
import { ApiError, api } from './api';
import { PASSWORD_RULE } from './password';

export interface Account {
  id: number;
  username: string;
  name: string;
  emoji: string | null;
  /** 팀 id. 없으면 팀 없음 */
  team: string | null;
  /** 속한 팀 수. 화면에서는 한 팀만 정한다 */
  teams: number;
  team_owner: boolean;
  admin: boolean;
  /** 뺀 계정 */
  left: boolean;
}

export interface Team {
  id: string;
  name: string;
  members: number;
  owners: string[];
}

const MESSAGES: Record<string, string> = {
  last_admin: '마지막 관리자는 뺄 수 없어요. 다른 관리자를 먼저 정해 주세요.',
  no_team: '팀을 먼저 정해 주세요.',
  name_taken: '이미 쓰고 있거나 쓸 수 없는 이름이에요.',
  invalid_name: '이름이 비었거나 너무 길어요.',
  username_taken: '이미 쓰고 있는 아이디예요.',
  invalid_username: '아이디는 영문, 숫자, 점, 밑줄, 빼기로 40자까지 적어 주세요.',
  account_name_taken: '다른 사람이 쓰는 이름이에요.',
  invalid_account_name: '이름은 1~20자로 쓰고 @ 로 시작할 수 없어요.',
  invalid_password: PASSWORD_RULE,
  self: '자기 계정에는 할 수 없어요.',
  not_found: '그사이 바뀌었어요. 다시 확인해 주세요.',
};

export function explain(e: unknown): string {
  if (!(e instanceof ApiError)) return '바꾸지 못했어요. 다시 시도해 주세요.';
  // 그사이 관리자에서 빠졌으면 관리 화면을 거둔다
  if (e.code === 'forbidden') {
    session.admin = false;
    return '관리자만 할 수 있어요.';
  }
  return MESSAGES[e.code] ?? e.message;
}

/** 바꾼다. 팀의 마지막 오너가 빠지면 먼저 묻는다. 바꿨으면 빈 글, 거절되면 그 까닭, 그만두면 null */
export async function change(path: string, body: object = {}): Promise<string | null> {
  const post = (more: object): Promise<unknown> => api(`/api/admin${path}`, { method: 'POST', body: JSON.stringify({ ...body, ...more }) });
  try {
    await post({});
    return '';
  } catch (e) {
    if (!(e instanceof ApiError && e.code === 'last_owner')) return explain(e);
  }
  const yes = await confirm.ask({
    title: '팀에 오너가 없어져요. 계속할까요?',
    detail: '오너가 없는 팀의 기억은 새로 쓰거나 제안할 수 없어요. 새 오너를 정하면 다시 쓸 수 있어요.',
    action: '계속',
    danger: true,
  });
  if (!yes) return null;
  try {
    await post({ sure: true });
    return '';
  } catch (e) {
    return explain(e);
  }
}

/** 바꾸고, 거절되면 그 까닭을 띄운다. 바꿨으면 true */
export async function act(path: string, body: object = {}): Promise<boolean> {
  const why = await change(path, body);
  if (why) toast.show(why);
  return why === '';
}
