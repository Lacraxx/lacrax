import { BookOpen, FileText, Plug, Sparkles, UserRound, Zap } from 'lucide-react';
import type { PieceKind } from '@lacrax/lib/api';

// What each piece is, at a glance: the same in a list, in the sheet of an agent and as it is made.
export const PIECE_ICONS: Record<PieceKind, typeof Zap> = {
  instructions: FileText,
  rule: BookOpen,
  skill: Sparkles,
  helper: UserRound,
  hook: Zap,
  server: Plug,
};
