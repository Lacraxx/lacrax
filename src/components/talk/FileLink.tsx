import type { ReactNode } from 'react';
import { classes } from '@lacrax/utils/classes';
import styles from './FileLink.module.css';

// A file that is named in a conversation, and where it leads.
export const FileLink = ({ onOpen, children }: { onOpen: () => void; children: ReactNode }) => (
  <button type="button" className={classes(styles.link, 'code')} onClick={onOpen}>
    {children}
  </button>
);
