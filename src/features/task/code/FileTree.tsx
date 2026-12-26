import { useT } from '@verbaly/react';
import { FileText, Folder } from 'lucide-react';
import { Option } from '@lacrax/components/ui/Option';
import type { TreeNode } from './tree';

// The folders of a project, which open in their place, and its files.
export function FileTree({
  nodes,
  depth = 0,
  ...around
}: {
  nodes: TreeNode[];
  depth?: number;
  selected: string;
  // Those that the agent changed.
  touched: Set<string>;
  isOpen: (folder: string) => boolean;
  onTurn: (folder: string) => void;
  onSelect: (path: string) => void;
}) {
  const t = useT();
  const { selected, touched, isOpen, onTurn, onSelect } = around;
  const indent = { paddingLeft: 10 + depth * 16 };
  return nodes.map(({ name, path, children }) =>
    children ? (
      <div key={path}>
        <Option
          dense
          className="muted"
          style={indent}
          aria-expanded={isOpen(path)}
          onClick={() => onTurn(path)}
        >
          <Folder size={16} aria-hidden />
          <span className="truncate">{name}</span>
        </Option>
        {isOpen(path) && <FileTree nodes={children} depth={depth + 1} {...around} />}
      </div>
    ) : (
      <Option
        key={path}
        dense
        style={indent}
        tip={path}
        aria-current={path === selected}
        onClick={() => onSelect(path)}
      >
        <FileText size={16} aria-hidden />
        <span className="grow truncate">{name}</span>
        {touched.has(path) && (
          <span className="amber" data-tip={t`Changed`} aria-label={t`Changed`}>
            M
          </span>
        )}
      </Option>
    ),
  );
}
