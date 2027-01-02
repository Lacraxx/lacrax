import { useT } from '@verbaly/react';
import { ListChecks, Plus } from 'lucide-react';
import { useApp } from '@lacrax/state/context';
import { useNewWork } from '@lacrax/state/useNewTask';
import { AiName } from '@lacrax/components/who/AiName';
import { AiOrb } from '@lacrax/components/who/AiOrb';
import { Choice } from '@lacrax/components/ui/Choice';
import { isNearEnd } from '@lacrax/components/ui/Meter';
import { Option } from '@lacrax/components/ui/Option';
import { Popover } from '@lacrax/components/ui/Popover';
import { Ring } from '@lacrax/components/ui/Ring';
import { Bone } from '@lacrax/components/ui/Skeleton';
import { useNow } from '@lacrax/hooks/useNow';
import { type AiInfo, aiName, canWork, ownAis, wholeName } from '@lacrax/utils/ais';
import { moveFocus } from '@lacrax/utils/focus';
import { formatMoment } from '@lacrax/utils/format';
import { standingOf, tightest } from '@lacrax/utils/usage';
import styles from './AiMenu.module.css';

// At the foot of the sidebar, the account with which new work starts, and behind it all of them.
export function AiMenu() {
  const app = useApp();
  const t = useT();
  const { own, startWith } = useNewWork();
  const ais = ownAis(app.ais);
  const shown = ais.includes(own) ? own : ais[0]!;
  const { used = 0, words, tone } = useStanding(shown);
  const said = `${wholeName(shown)}: ${words}`;
  // The first time ever, before its account answers.
  const isComing = !shown.account && shown.checking;
  return (
    <section className={styles.ais} aria-label={t`Your AIs`}>
      <Popover
        name={t`Your AIs`}
        role="menu"
        side="above"
        start="[aria-checked=true]"
        onKeyDown={(e) => moveFocus(e, '[role=menuitemradio], [role=menuitem]')}
        button={(opens) => (
          <Option
            className={styles.button}
            aria-current={app.view === 'ais'}
            // Folded, its words are only there.
            aria-label={app.folded ? said : undefined}
            tip={app.folded ? said : undefined}
            {...opens}
          >
            <Ring used={used} size={34}>
              <AiOrb ai={shown.id} size={24} />
            </Ring>
            <span className={styles.words}>
              <span className="truncate">
                <AiName ai={shown} />
              </span>
              <small className={tone}>{isComing ? <Bone width={62} /> : words}</small>
            </span>
          </Option>
        )}
      >
        {(close) => (
          <>
            <p className={styles.title}>{t`New work starts with`}</p>
            {ais.map((ai) => (
              <Line
                key={ai.id}
                ai={ai}
                isChosen={ai === own}
                onChoose={() => {
                  close();
                  // One that cannot work yet says what it lacks in its card.
                  if (canWork(ai)) startWith(ai);
                  else app.showView('ais');
                }}
              />
            ))}
            <hr className={styles.line} />
            {ais.some(canWork) && (
              <Option
                role="menuitem"
                onClick={() => {
                  close();
                  app.openDialog('account');
                }}
              >
                <Plus size={16} aria-hidden />
                {t`Add account`}
              </Option>
            )}
            <Option
              role="menuitem"
              onClick={() => {
                close();
                app.showView('ais');
              }}
            >
              <ListChecks size={16} aria-hidden />
              {t`See your AIs`}
            </Option>
          </>
        )}
      </Popover>
    </section>
  );
}

// In a few words, which turn amber while there is still something left.
function useStanding(ai: AiInfo) {
  const t = useT();
  const standing = standingOf(t, ai, useNow(60000));
  const isHigh = standing.used !== undefined && isNearEnd(standing.used);
  return { ...standing, tone: isHigh && standing.tone === 'muted' ? 'amber' : standing.tone };
}

function Line({ ai, isChosen, onChoose }: { ai: AiInfo; isChosen: boolean; onChoose: () => void }) {
  const t = useT();
  const now = useNow(60000);
  const { used, words, tone } = useStanding(ai);
  const resets = tightest(ai.limits, now)?.resets_at ?? 0;
  const moment = formatMoment(resets, true);
  const renews = canWork(ai) && used !== undefined && used < 1 && resets > now;
  return (
    <Choice
      picture={
        <Ring used={used ?? 0} size={32}>
          <AiOrb ai={ai.id} size={22} />
        </Ring>
      }
      name={aiName(ai.id)}
      mark={ai.name && <span className={styles.account}>{ai.name}</span>}
      note={
        <span className={tone}>{renews ? t`{${used}:percent} used, renews ${moment}` : words}</span>
      }
      isChosen={isChosen}
      onChoose={onChoose}
    />
  );
}
