import { Fragment } from 'react';
import { namedIn } from '@lacrax/utils/mentions';
import { FileLink } from './FileLink';

// To where that file is, if it can still be seen.
export type OpenFile = (path: string) => (() => void) | undefined;

// What the person wrote, as it is, with each file that they named leading to it.
export const Words = ({ text, openFile }: { text: string; openFile?: OpenFile }) =>
  namedIn(text, (path) => !!openFile?.(path)).map(({ text, path }, i) => {
    const open = path && openFile?.(path);
    return open ? (
      <FileLink key={i} onOpen={open}>
        {text}
      </FileLink>
    ) : (
      <Fragment key={i}>{text}</Fragment>
    );
  });
