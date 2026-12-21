// SPDX-License-Identifier: AGPL-3.0-only

import { WORKER_READY, type FormulaRequest } from './formula-protocol.ts';
import { renderFormula } from './render-formula.ts';

addEventListener('message', ({ data }: MessageEvent<FormulaRequest>) => {
	postMessage(renderFormula(data.tex, data.display));
});
postMessage(WORKER_READY);
