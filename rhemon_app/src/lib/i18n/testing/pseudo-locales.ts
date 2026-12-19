// SPDX-License-Identifier: AGPL-3.0-only

import { mkdir, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { compile } from '@inlang/paraglide-js';
import baseCatalog from '../../../../messages/en.json' with { type: 'json' };
import paraglideConfig from '../../../../project.inlang/paraglide.config.ts';
import settings from '../../../../project.inlang/settings.json' with { type: 'json' };

const APP_DIRECTORY = path.resolve(import.meta.dirname, '../../../..');

export const PSEUDO_LOCALES = ['en', 'de', 'ar'] as const;

export type PseudoLocale = (typeof PSEUDO_LOCALES)[number];

export interface PseudoLocaleModules {
	load: (module: 'messages' | 'runtime' | 'server') => Promise<Record<string, unknown>>;
	remove: () => Promise<void>;
}

export function pseudoTranslate(locale: PseudoLocale, text: string): string {
	return locale === settings.baseLocale ? text : `[${locale}] ${text}`;
}

export async function compilePseudoLocales(): Promise<PseudoLocaleModules> {
	const directory = await mkdtemp(path.join(tmpdir(), 'rhemon-pseudo-locales-'));
	const project = path.join(directory, 'project.inlang');
	const outdir = path.join(directory, 'paraglide');
	await mkdir(project);
	await writeFile(path.join(directory, 'package.json'), JSON.stringify({ type: 'module' }));
	await writeFile(
		path.join(project, 'settings.json'),
		JSON.stringify({
			...settings,
			locales: PSEUDO_LOCALES,
			modules: settings.modules.map((module) => toRelativePath(directory, module)),
			'plugin.inlang.icu-messageformat-1': { pathPattern: './{locale}.json' }
		})
	);
	for (const locale of PSEUDO_LOCALES) {
		await writeFile(
			path.join(directory, `${locale}.json`),
			JSON.stringify(translateCatalog(locale))
		);
	}
	await compile({ ...paraglideConfig, project, outdir });
	return {
		load: (module) =>
			import(/* @vite-ignore */ pathToFileURL(path.join(outdir, `${module}.js`)).href) as Promise<
				Record<string, unknown>
			>,
		remove: () => rm(directory, { recursive: true, force: true })
	};
}

function toRelativePath(directory: string, module: string): string {
	return path.relative(directory, path.resolve(APP_DIRECTORY, module)).replaceAll('\\', '/');
}

function translateCatalog(locale: PseudoLocale): Record<string, string> {
	return Object.fromEntries(
		Object.entries(baseCatalog).map(([key, text]) => [key, pseudoTranslate(locale, text)])
	);
}
