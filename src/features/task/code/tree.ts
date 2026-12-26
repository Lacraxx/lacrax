export interface TreeNode {
  name: string;
  path: string;
  // Of a folder, what is in it.
  children?: TreeNode[];
}

const folderOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf('/'), 0));
const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1);

const foldersFirst = (a: TreeNode, b: TreeNode) =>
  Number(!!b.children) - Number(!!a.children) || a.name.localeCompare(b.name);

// The files of a project in their folders, which are only known by the files in them.
export function treeOf(paths: string[]) {
  const top: TreeNode[] = [];
  const folders = new Map([['', top]]);
  const insideOf = (folder: string): TreeNode[] => {
    const known = folders.get(folder);
    if (known) return known;
    const children: TreeNode[] = [];
    folders.set(folder, children);
    insideOf(folderOf(folder)).push({ name: nameOf(folder), path: folder, children });
    return children;
  };
  for (const path of paths) insideOf(folderOf(path)).push({ name: nameOf(path), path });
  for (const children of folders.values()) children.sort(foldersFirst);
  return top;
}
