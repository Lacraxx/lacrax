import { ArrowLeft, Maximize2, Minimize2, X } from 'lucide-react';
import { type ReactNode, useEffect, useRef } from 'react';
import { classes } from '@lacrax/utils/classes';
import { IconButton } from './IconButton';
import { ResizeHandle } from './ResizeHandle';
import styles from './SidePanel.module.css';

// As it opens the first time, and never narrower: what is in it is made for this.
export const NARROWEST = 324;
const WIDEST = 640;
// In a sheet of this or less it goes over the page. The same number is in its styles.
export const COVERS = 1020;

// What is next to a page only while it is wanted. In a narrow sheet it goes over it.
export function SidePanel({
  title,
  heading,
  tools,
  back,
  onBack,
  close,
  onClose,
  enlarged,
  width,
  narrowest = NARROWEST,
  widest = WIDEST,
  resize,
  onResize,
  fills,
  className,
  children,
}: {
  title: string;
  // What is read in the place of its title, like its tabs.
  heading?: ReactNode;
  // Its own buttons, before the one that closes it.
  tools?: ReactNode;
  // The names of its buttons. There is a way back only with something to go back to.
  back?: string;
  onBack?: () => void;
  close: string;
  onClose: () => void;
  // It can take the place of the page that it is next to. The name says what its button does now.
  enlarged?: { isOn: boolean; name: string; onTurn: () => void };
  width: number;
  narrowest?: number;
  widest?: number;
  // The name of the edge that makes it wider.
  resize: string;
  onResize: (width: number) => void;
  // What is in it takes all of it, and scrolls on its own.
  fills?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const panel = useRef<HTMLElement>(null);
  // Whoever opened it goes on from here, also with the keyboard.
  const isOpen = useRef(false);
  useEffect(() => {
    const at = document.activeElement;
    // What was pressed in it left with what was there. Who writes in another place stays there.
    if ((!isOpen.current && !panel.current?.contains(at)) || at === document.body)
      panel.current?.focus({ preventScroll: true });
    isOpen.current = true;
  }, [title]);
  const isEnlarged = !!enlarged?.isOn;
  return (
    <div className={classes(styles.frame, className)} data-enlarged={isEnlarged || undefined}>
      {!isEnlarged && (
        <ResizeHandle
          name={resize}
          edge="left"
          value={width}
          min={narrowest}
          max={widest}
          onChange={onResize}
        />
      )}
      <aside
        ref={panel}
        className={styles.panel}
        style={{ width: isEnlarged ? undefined : width }}
        aria-label={title}
        tabIndex={-1}
        onKeyDown={(e) => {
          if (e.key !== 'Escape' || e.nativeEvent.isComposing) return;
          (isEnlarged ? enlarged.onTurn : (onBack ?? onClose))();
        }}
      >
        <header data-heading={heading ? true : undefined}>
          {onBack && back && (
            <IconButton name={back} onClick={onBack}>
              <ArrowLeft size={16} />
            </IconButton>
          )}
          {heading ?? <h2 className="grow truncate">{title}</h2>}
          {heading && <span className="grow" />}
          {tools}
          {enlarged && (
            <IconButton name={enlarged.name} onClick={enlarged.onTurn}>
              {isEnlarged ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
            </IconButton>
          )}
          <IconButton name={close} onClick={onClose}>
            <X size={16} />
          </IconButton>
        </header>
        <div className={styles.inside} data-fills={fills}>
          {children}
        </div>
      </aside>
    </div>
  );
}
