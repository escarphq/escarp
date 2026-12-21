// SPDX-License-Identifier: AGPL-3.0-only

import type { FormulaDisplay } from './math-tree.ts';

export interface FormulaRequest {
	tex: string;
	display: FormulaDisplay;
}

export const WORKER_READY = 'ready';
