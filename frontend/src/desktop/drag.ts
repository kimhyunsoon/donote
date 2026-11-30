/** 파일을 끌고 있는지. 글자나 링크를 끄는 것은 건드리지 않는다 */
export function hasFiles(e: DragEvent): boolean {
  return e.dataTransfer?.types.includes('Files') ?? false;
}

/** 놓인 파일. 폴더는 빼고 준다 */
export function droppedFiles(e: DragEvent): File[] {
  const items = [...(e.dataTransfer?.items ?? [])].filter((i) => i.kind === 'file');
  return items.flatMap((i) => {
    const f = i.webkitGetAsEntry()?.isDirectory ? null : i.getAsFile();
    return f ? [f] : [];
  });
}
