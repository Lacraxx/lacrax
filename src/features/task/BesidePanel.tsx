import { useT } from '@verbaly/react';
import { CodeXml } from 'lucide-react';
import type { ReactNode } from 'react';
import { type BesideName, useApp } from '@lacrax/state/context';
import { IconButton } from '@lacrax/components/ui/IconButton';
import { Segments } from '@lacrax/components/ui/Segments';
import { SidePanel } from '@lacrax/components/ui/SidePanel';
import { panelOf, Tabs } from '@lacrax/components/ui/Tabs';
import { api, type Task } from '@lacrax/lib/api';
import { openInEditor } from '@lacrax/utils/editors';
import styles from './BesidePanel.module.css';

// Code cannot be read in less, and with more there is the whole sheet.
const [NARROWEST, WIDEST] = [400, 900];

// What there is to know of a task, next to its chat. What it changed can take its place.
export function BesidePanel({
  task,
  shown,
  onShow,
  hasChanges,
  isWide,
  onWiden,
  onClose,
  className,
  children,
}: {
  task: Task;
  // Its details are another panel: these two are where they lead.
  shown: Exclude<BesideName, 'details'>;
  onShow: (shown: BesideName) => void;
  hasChanges: boolean;
  // In the place of the chat.
  isWide: boolean;
  onWiden: (isWide: boolean) => void;
  onClose: () => void;
  className?: string;
  children: ReactNode;
}) {
  const app = useApp();
  const t = useT();
  const { review_width, two_columns } = app.settings;
  const name = t`Changes and files`;
  return (
    <SidePanel
      title={name}
      heading={
        <Tabs
          id="beside"
          name={name}
          tabs={[
            ['changes', t`Changes`],
            ['files', t`Files`],
          ]}
          chosen={shown}
          onChoose={onShow}
        />
      }
      tools={
        <>
          {isWide && shown === 'changes' && hasChanges && (
            <Segments
              name={t`How they are seen`}
              options={[
                ['one', t`Unified`],
                ['two', t`Two columns`],
              ]}
              chosen={two_columns ? 'two' : 'one'}
              onChoose={(how) => app.updateSettings({ two_columns: how === 'two' })}
            />
          )}
          <IconButton
            name={openInEditor(t, app.settings)}
            onClick={() => void app.run(() => api.openEditor(task.id))}
          >
            <CodeXml size={16} />
          </IconButton>
        </>
      }
      enlarged={{
        isOn: isWide,
        name: isWide ? t`Back to the chat` : t`Make it bigger`,
        onTurn: () => onWiden(!isWide),
      }}
      back={t`Back to the details`}
      onBack={() => onShow('details')}
      close={t`Close`}
      onClose={onClose}
      width={review_width}
      narrowest={NARROWEST}
      widest={WIDEST}
      resize={t`Width of the panel`}
      onResize={(width) => app.updateSettings({ review_width: width })}
      fills
      className={className}
    >
      <div className={styles.shown} {...panelOf('beside', shown)}>
        {children}
      </div>
    </SidePanel>
  );
}
