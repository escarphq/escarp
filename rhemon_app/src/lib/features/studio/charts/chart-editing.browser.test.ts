// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, query, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;

const dialog = page.getByRole('dialog', { name: 'Data' });

let session: StudioSession;

async function openShell() {
	const server = new FakeDraftServer();
	const services = {
		api: server,
		profileDocuments: server.profileDocuments,
		local: new FakeLocalDrafts(),
		lease: new FakeLeases().open(),
		writer: 'writer',
		createDocument: () => createNewDocument(generateUuidV7, 'article')
	};
	const result = await openDocument({ kind: 'new', id: 'new-1' }, services, false);
	if (result.kind !== 'ready') throw new Error(`Opening ended with ${result.kind}`);
	const ShellInStudio: Component = (internals) => {
		session = new StudioSession({
			opening: result.opening,
			services,
			onBound: () => undefined,
			onSignedIn: () => undefined,
			reopen: () => undefined,
			reloadAfterRedaction: () => undefined
		});
		setStudioSession(session);
		return StudioShell(internals, {});
	};
	await openPage(WINDOW_WIDTH, ShellInStudio, {});
}

async function insertChart() {
	session.panels.leftTab = 'insert';
	await page.getByRole('button', { name: 'Chart', exact: true }).click();
}

function readChartNode() {
	const chart = Object.values(session.document.nodes).find(({ type }) => type === 'chart');
	if (!chart) throw new Error('The document has no chart');
	return chart;
}

function pasteText(text: string) {
	const clipboardData = new DataTransfer();
	clipboardData.setData('text/plain', text);
	document.activeElement?.dispatchEvent(
		new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true })
	);
}

function countBars(): number {
	return document.querySelectorAll('.stage .chart .bar').length;
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
	await page.viewport(WINDOW_WIDTH, 900);
	await insertChart();
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('chart editing', () => {
	it('starts empty and turns typed data into a drawn chart', async () => {
		expect(readChartNode()).toMatchObject({ title: '', categories: [], series: [] });
		await page.getByRole('button', { name: 'Add data' }).click();
		await expect.element(dialog.getByRole('textbox', { name: 'Category in row 1' })).toHaveFocus();

		await userEvent.keyboard('Berlin{ArrowRight}3.7{Enter}0{Enter}');
		await expect.element(dialog.getByRole('textbox', { name: 'Series 1, Row 3' })).toHaveFocus();
		expect(readChartNode()).toMatchObject({
			categories: ['Berlin', ''],
			series: [{ name: '', values: [3.7, 0] }]
		});

		await userEvent.keyboard('{ArrowUp}{Delete}{Enter}');
		expect(readChartNode().series).toEqual([{ name: '', values: [3.7, null] }]);
		await userEvent.keyboard('{Control>}z{/Control}');
		expect(readChartNode().series).toEqual([{ name: '', values: [3.7, 0] }]);

		await dialog.getByRole('button', { name: 'Done' }).click();
		await expect.poll(countBars).toBe(2);
		await expect.element(page.getByRole('button', { name: 'Add data' })).not.toBeInTheDocument();
	});

	it('takes over a pasted table, reorders it by keyboard and keeps it when the type changes', async () => {
		(page.getByRole('textbox', { name: 'Category in row 1' }).element() as HTMLElement).focus();
		pasteText('Jahr\tNord\tSüd\n2019\t1,5\t2\n2020\t\t-3');
		await expect.element(page.getByText('3 values pasted.')).toBeVisible();
		await expect.poll(countBars).toBe(3);

		await page.getByRole('textbox', { name: 'Süd, 2020' }).click();
		await userEvent.keyboard('{Alt>}{ArrowUp}{/Alt}');
		await expect.element(page.getByRole('textbox', { name: 'Süd, 2020' })).toHaveFocus();
		const data = {
			categories: ['2020', '2019'],
			series: [
				{ name: 'Nord', values: [null, 1.5] },
				{ name: 'Süd', values: [-3, 2] }
			]
		};
		expect(readChartNode()).toMatchObject(data);

		await userEvent.keyboard('zwei{Enter}');
		await expect.element(page.getByText(/“zwei” is not a number/)).toBeVisible();
		await page.getByRole('radio', { name: 'Pie' }).click();
		await expect.element(page.getByText(/A pie chart shows one series/)).toBeVisible();
		expect(readChartNode()).toMatchObject({ ...data, chart: 'pie' });
		await page.getByRole('radio', { name: 'Line' }).click();
		await page.getByRole('tab', { name: 'Design' }).click();
	});

	it('keeps long tables usable without rendering every row', async () => {
		(page.getByRole('textbox', { name: 'Category in row 1' }).element() as HTMLElement).focus();
		pasteText(Array.from({ length: 300 }, (_, row) => `Place ${row + 1}\t${row}`).join('\n'));
		await expect.element(page.getByText('300 values pasted.')).toBeVisible();
		await page.getByRole('button', { name: 'Edit data in a larger window' }).click();
		expect(document.querySelectorAll('dialog [role="row"]').length).toBeLessThan(80);

		query('dialog [role="grid"]').scrollTo({ top: 1e6 });
		await dialog.getByRole('textbox', { name: 'Series 1, Place 300' }).click();
		await userEvent.keyboard('7{Enter}{ArrowLeft}Last');
		await dialog.getByRole('button', { name: 'Done' }).click();

		const { categories, series } = readChartNode();
		expect(categories).toHaveLength(301);
		expect((categories as string[]).at(-1)).toBe('Last');
		expect((series as { values: number[] }[])[0].values.slice(-2)).toEqual([7, null]);
	});
});
