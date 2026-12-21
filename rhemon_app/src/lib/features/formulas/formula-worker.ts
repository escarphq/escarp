// SPDX-License-Identifier: AGPL-3.0-only

import { parentPort } from 'node:worker_threads';
import type { FormulaDisplay } from './math-tree.ts';
import { renderFormula } from './render-formula.ts';

export interface FormulaRequest {
	tex: string;
	display: FormulaDisplay;
}

parentPort?.on('message', ({ tex, display }: FormulaRequest) => {
	parentPort?.postMessage(renderFormula(tex, display));
});
parentPort?.postMessage('ready');
