// SPDX-License-Identifier: AGPL-3.0-only

import { DEFINITIONS } from './find-source-problem.ts';
import { UnrenderableFormulaError } from './formula-problem.ts';

interface Token {
	text: string;
}

interface MacroContext {
	future: () => Token;
	popToken: () => Token;
	pushTokens: (tokens: Token[]) => void;
}

type Guard = (context: MacroContext) => undefined;

const LIBRARY_STATE: ReadonlySet<string> = new Set(['\\df@tag', '\\@eqnsw']);
const MAX_ARGUMENTS_LENGTH = 30;
const ENVIRONMENT = /^\{([a-zA-Z]+\*?)\}/;
const COUNTED_ENVIRONMENT = /^\{align(?:ed)?at\*?\}/;
const COLUMN_COUNT = /^\{align(?:ed)?at\*?\}\{\d{1,2}\}/;

function readAhead(context: MacroContext): string {
	const tokens: Token[] = [];
	while (tokens.length < MAX_ARGUMENTS_LENGTH && context.future().text !== 'EOF') {
		tokens.push(context.popToken());
	}
	const text = tokens.map((token) => token.text).join('');
	context.pushTokens(tokens.reverse());
	return text.replaceAll(' ', '');
}

function guardEnvironment(context: MacroContext): undefined {
	const following = readAhead(context);
	const isSafe = COUNTED_ENVIRONMENT.test(following)
		? COLUMN_COUNT.test(following)
		: ENVIRONMENT.test(following);
	if (!isSafe) throw new UnrenderableFormulaError({ code: 'syntax' });
}

function guardDefinition(command: string): Guard {
	return (context) => {
		if (command === '\\gdef' && LIBRARY_STATE.has(context.future().text)) return undefined;
		throw new UnrenderableFormulaError({ code: 'definition', command });
	};
}

export function createParsingGuards(): Record<string, Guard> {
	return {
		'\\begin': guardEnvironment,
		...Object.fromEntries([...DEFINITIONS].map((command) => [command, guardDefinition(command)]))
	};
}
