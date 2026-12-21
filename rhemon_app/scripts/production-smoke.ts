// SPDX-License-Identifier: AGPL-3.0-only

import { spawn, type ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { fileURLToPath } from 'node:url';

const APP_DIRECTORY = fileURLToPath(new URL('..', import.meta.url));
const LOOPBACK = '127.0.0.1';
const STARTUP_TIMEOUT_MS = 20_000;
const STARTUP_POLL_MS = 150;
const SWITCH_ERROR = 'RHEMON_STUDIO_ENABLED must be true or false.';

const ARTICLE_ID = '0198f2d0-0000-7000-8000-000000000010';
const ROOT_ID = '0198f2d0-0000-7000-8000-000000000900';
const HEADING_ID = '0198f2d0-0000-7000-8000-000000000901';
const ARTICLE_PATH = '/articles/en/granite';
const TRANSLATE_PATH = `/edit/translate/${ARTICLE_ID}`;
const EDITING_LINK = /href="[^"]*\/(?:studio|edit)[/"]/;
const FORMULA_ID = '0198f2d0-0000-7000-8000-000000000902';
const COSTLY_FORMULA_ID = '0198f2d0-0000-7000-8000-000000000903';
const COSTLY_FORMULA = `${'\\equilibriumRight{'.repeat(40)}x${'}'.repeat(40)}`;
const ARTICLE = {
	id: ARTICLE_ID,
	slug: 'granite',
	language: 'en',
	title: 'Granite',
	translation_source: null,
	revision: {
		id: '0198f2d0-0000-7000-8000-000000000002',
		parent_id: null,
		author: null,
		summary: '',
		created_at: '2026-12-15T10:00:00Z'
	},
	document: {
		schema: 1,
		root: ROOT_ID,
		nodes: {
			[ROOT_ID]: { type: 'article', children: [HEADING_ID, FORMULA_ID, COSTLY_FORMULA_ID] },
			[HEADING_ID]: { type: 'heading', content: [{ type: 'text', text: 'Granite' }] },
			[FORMULA_ID]: { type: 'formula', tex: '\\frac{a}{b}', alt: 'a over b' },
			[COSTLY_FORMULA_ID]: { type: 'formula', tex: COSTLY_FORMULA }
		},
		sources: {}
	}
};
const TRANSLATIONS = {
	group_id: null,
	translations: [{ article_id: ARTICLE_ID, language: 'en', slug: 'granite', title: 'Granite' }]
};

const EDITING_PATHS = [
	'/studio',
	'/studio/',
	`/studio/${ARTICLE_ID}`,
	'/studio/drafts/new',
	'/studio/drafts/profile',
	`/studio/translate/${ARTICLE_ID}?language=de`,
	'/%73tudio/drafts/new',
	'/edit',
	'/edit/',
	`/edit/${ARTICLE_ID}`,
	'/edit/drafts/new',
	`${TRANSLATE_PATH}?language=de`,
	'/%65dit/drafts/new'
];
const DISABLED_VALUES: (string | undefined)[] = [undefined, '', 'false'];
const INVALID_VALUES = ['TRUE', 'yes', '1', ' true'];

interface RunningApp {
	origin: string;
	process: ChildProcess;
	output: () => string;
}

const failures: string[] = [];
let passed = 0;

function expectThat(description: string, condition: boolean): void {
	if (condition) {
		passed += 1;
		return;
	}
	failures.push(description);
	console.error(`failed: ${description}`);
}

function describeValue(value: string | undefined): string {
	return value === undefined ? 'unset' : JSON.stringify(value);
}

async function listen(server: Server): Promise<number> {
	server.listen(0, LOOPBACK);
	await once(server, 'listening');
	return (server.address() as AddressInfo).port;
}

async function findFreePort(): Promise<number> {
	const server = createServer();
	const port = await listen(server);
	server.close();
	await once(server, 'close');
	return port;
}

function startMockApi(): Server {
	return createServer((request, response) => {
		const { pathname } = new URL(request.url ?? '/', 'http://api');
		const send = (status: number, body: unknown) => {
			response.writeHead(status, { 'content-type': 'application/json' });
			response.end(JSON.stringify(body));
		};
		if (pathname.endsWith('/translations')) return send(200, TRANSLATIONS);
		if (/^\/api\/v1\/articles\/[^/]+$/.test(pathname)) return send(200, ARTICLE);
		send(404, { error: { code: 'not_found', message: 'Not found' } });
	});
}

async function startApp(apiPort: number, studio: string | undefined): Promise<RunningApp> {
	const port = await findFreePort();
	const origin = `http://${LOOPBACK}:${port}`;
	const env: NodeJS.ProcessEnv = {
		...process.env,
		RHEMON_API_URL: `http://${LOOPBACK}:${apiPort}`,
		PORT: String(port),
		HOST: LOOPBACK,
		ORIGIN: origin
	};
	delete env.RHEMON_STUDIO_ENABLED;
	if (studio !== undefined) env.RHEMON_STUDIO_ENABLED = studio;
	const child = spawn(process.execPath, ['build/index.js'], { cwd: APP_DIRECTORY, env });
	let output = '';
	child.stdout.on('data', (chunk: Buffer) => (output += chunk.toString()));
	child.stderr.on('data', (chunk: Buffer) => (output += chunk.toString()));
	return { origin, process: child, output: () => output };
}

async function waitUntilReady(app: RunningApp): Promise<boolean> {
	const deadline = Date.now() + STARTUP_TIMEOUT_MS;
	while (Date.now() < deadline) {
		if (app.process.exitCode !== null) return false;
		try {
			await fetch(`${app.origin}/robots.txt`);
			return true;
		} catch {
			await new Promise((resolve) => setTimeout(resolve, STARTUP_POLL_MS));
		}
	}
	return false;
}

async function waitForExit(app: RunningApp): Promise<number | null> {
	if (app.process.exitCode !== null) return app.process.exitCode;
	const timeout = new Promise<'running'>((resolve) =>
		setTimeout(() => resolve('running'), STARTUP_TIMEOUT_MS)
	);
	const exit = once(app.process, 'exit').then(() => app.process.exitCode);
	const result = await Promise.race([exit, timeout]);
	if (result === 'running') {
		app.process.kill();
		return null;
	}
	return result;
}

async function stopApp(app: RunningApp): Promise<void> {
	if (app.process.exitCode !== null) return;
	app.process.kill();
	await once(app.process, 'exit');
}

async function fetchPage(origin: string, path: string, redirect: RequestRedirect = 'manual') {
	const response = await fetch(origin + path, { redirect });
	return { response, html: await response.text() };
}

async function checkSharedPages(app: RunningApp, label: string): Promise<void> {
	const robots = await (await fetch(`${app.origin}/robots.txt`)).text();
	expectThat(`${label}: robots.txt excludes Studio`, /^Disallow: \/studio$/m.test(robots));
	expectThat(`${label}: robots.txt excludes the editor`, /^Disallow: \/edit$/m.test(robots));
	const { response } = await fetchPage(app.origin, '/');
	const policy = response.headers.get('content-security-policy') ?? '';
	expectThat(
		`${label}: the home page sends a nonce-based content security policy`,
		/script-src 'self' 'nonce-[^']+'/.test(policy) && policy.includes("frame-ancestors 'none'")
	);
}

async function checkDisabledStudio(apiPort: number, value: string | undefined): Promise<void> {
	const label = `Studio off (${describeValue(value)})`;
	const app = await startApp(apiPort, value);
	try {
		expectThat(`${label}: the app starts`, await waitUntilReady(app));
		for (const path of EDITING_PATHS) {
			const { response, html } = await fetchPage(app.origin, path);
			expectThat(`${label}: ${path} answers 404`, response.status === 404);
			expectThat(
				`${label}: ${path} is not indexed`,
				response.headers.get('x-robots-tag') === 'noindex'
			);
			expectThat(`${label}: ${path} has no JavaScript notice`, !html.includes('<noscript>'));
		}
		const { html } = await fetchPage(app.origin, ARTICLE_PATH);
		expectThat(`${label}: the article renders`, html.includes('Granite'));
		expectThat(`${label}: the article offers no editing`, !EDITING_LINK.test(html));
		expectThat(`${label}: the formula renders`, html.split('<mfrac').length === 2);
		expectThat(`${label}: the costly formula shows its source`, html.includes(COSTLY_FORMULA));
		await checkSharedPages(app, label);
	} finally {
		await stopApp(app);
	}
}

async function checkEnabledStudio(apiPort: number): Promise<void> {
	const label = 'Studio on';
	const app = await startApp(apiPort, 'true');
	try {
		expectThat(`${label}: the app starts`, await waitUntilReady(app));
		for (const path of EDITING_PATHS) {
			const { response, html } = await fetchPage(app.origin, path, 'follow');
			expectThat(`${label}: ${path} answers 200`, response.status === 200);
			expectThat(
				`${label}: ${path} is not indexed`,
				response.headers.get('x-robots-tag') === 'noindex'
			);
			expectThat(`${label}: ${path} explains the need for JavaScript`, html.includes('<noscript>'));
		}
		const { response, html } = await fetchPage(app.origin, ARTICLE_PATH);
		expectThat(`${label}: the article is indexable`, response.headers.get('x-robots-tag') === null);
		expectThat(`${label}: the article offers a translation`, html.includes(TRANSLATE_PATH));
		await checkSharedPages(app, label);
	} finally {
		await stopApp(app);
	}
}

async function checkInvalidSwitch(apiPort: number, value: string): Promise<void> {
	const label = `Studio ${describeValue(value)}`;
	const app = await startApp(apiPort, value);
	const exitCode = await waitForExit(app);
	expectThat(`${label}: the app refuses to start`, exitCode !== null && exitCode !== 0);
	expectThat(`${label}: the app names the variable`, app.output().includes(SWITCH_ERROR));
}

const api = startMockApi();
const apiPort = await listen(api);
try {
	for (const value of DISABLED_VALUES) await checkDisabledStudio(apiPort, value);
	await checkEnabledStudio(apiPort);
	for (const value of INVALID_VALUES) await checkInvalidSwitch(apiPort, value);
} finally {
	api.close();
}
console.log(`${passed} checks passed, ${failures.length} failed`);
process.exitCode = failures.length === 0 ? 0 : 1;
