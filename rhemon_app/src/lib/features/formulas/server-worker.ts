// SPDX-License-Identifier: AGPL-3.0-only

import { parentPort } from 'node:worker_threads';
import { WORKER_READY, type FormulaRequest } from './formula-protocol.ts';
import { renderFormula } from './render-formula.ts';

parentPort?.on('message', ({ tex, display }: FormulaRequest) => {
	parentPort?.postMessage(renderFormula(tex, display));
});
parentPort?.postMessage(WORKER_READY);
