import { useT } from '@verbaly/react';
import { MessageCircle } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { Option } from '@lacrax/components/ui/Option';
import { Popover } from '@lacrax/components/ui/Popover';
import type { Task } from '@lacrax/lib/api';
import { moveFocus } from '@lacrax/utils/focus';
import { chatsOf, lastChats, mostUrgent, signOf } from '@lacrax/utils/lists';
import { isUnread, needsYou, statusOf, titleOf } from '@lacrax/utils/tasks';
import { Row } from './Row';
import { Section } from './Section';
import { SignMark, TaskSigns } from './TaskSigns';
import styles from './ChatSection.module.css';

// The rest are in their own page.
const RECENT = 5;

// What they talk about with no project: the last ones, and all of those that wait or work.
export function ChatSection() {
  const app = useApp();
  const t = useT();
  const chats = chatsOf(app.tasks);
  const last = lastChats(chats, RECENT);
  if (!chats.length) return null;
  const hasMore = chats.length > last.length;
  return (
    <Section id="chats" name={t`Chats`} count={chats.length} waits={chats.some(needsYou)}>
      {app.folded ? (
        <AllChats chats={last} hasMore={hasMore} />
      ) : (
        <>
          {last.map((chat) => (
            <ChatRow key={chat.id} chat={chat} />
          ))}
          {hasMore && (
            <Option
              className={styles.all}
              aria-current={app.view === 'chats'}
              onClick={() => app.showView('chats')}
            >
              {t`See all of them`}
            </Option>
          )}
        </>
      )}
    </Section>
  );
}

// What is read out of a chat, where the others see a mark.
function useSaid() {
  const app = useApp();
  const t = useT();
  return (chat: Task) => {
    const status = isUnread(chat) ? t`Not read yet` : signOf(chat) && statusOf(t, chat);
    return [app.agent(chat.agent)?.name, status].filter(Boolean).join('. ');
  };
}

function ChatRow({ chat }: { chat: Task }) {
  const app = useApp();
  const t = useT();
  const title = titleOf(t, chat);
  const said = useSaid()(chat);
  return (
    <Row
      kind="task"
      id={chat.id}
      name={title}
      isPinned={chat.is_pinned}
      tip={title}
      aria-current={app.selected?.id === chat.id}
      onClick={() => app.openTask(chat.id)}
    >
      <span className="grow truncate">{title}</span>
      {said && <span className="visually-hidden">{said}</span>}
      <TaskSigns task={chat} />
    </Row>
  );
}

// With only icons left, one title is not told from another: one icon for all of them.
function AllChats({ chats, hasMore }: { chats: Task[]; hasMore: boolean }) {
  const app = useApp();
  const t = useT();
  const say = useSaid();
  const urgent = mostUrgent(chats);
  const how = urgent && say(urgent);
  const name = t`Chats`;
  return (
    <Popover
      name={name}
      role="menu"
      start="[aria-current=true], [role=menuitem]"
      onKeyDown={(e) => moveFocus(e, '[role=menuitem]')}
      button={(opens) => (
        <Option
          tip={name}
          aria-label={[name, how].filter(Boolean).join(', ')}
          aria-current={app.selected?.project === '' || app.view === 'chats'}
          {...opens}
        >
          <span className={styles.bubble} aria-hidden>
            <MessageCircle size={14} />
            {urgent && <SignMark sign={signOf(urgent)!} />}
          </span>
        </Option>
      )}
    >
      {(close) => {
        const go = (to: () => void) => () => {
          close();
          to();
        };
        return (
          <>
            {chats.map((chat) => (
              <Option
                key={chat.id}
                role="menuitem"
                aria-current={app.selected?.id === chat.id}
                onClick={go(() => app.openTask(chat.id))}
              >
                <span className="grow truncate">{titleOf(t, chat)}</span>
                <span className="visually-hidden">{say(chat)}</span>
                <TaskSigns task={chat} />
              </Option>
            ))}
            {hasMore && (
              <Option
                role="menuitem"
                className={styles.all}
                onClick={go(() => app.showView('chats'))}
              >
                {t`See all of them`}
              </Option>
            )}
          </>
        );
      }}
    </Popover>
  );
}
