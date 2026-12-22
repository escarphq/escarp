// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { setNodeField } from '#lib/features/documents/operations.ts';
import type { NodeId, NodeStyle } from '#lib/features/documents/types.ts';
import { insertShape } from '../canvas/actions.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';
import { readStylePresets } from './style-presets.ts';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;
const CARD: NodeStyle = { border: { color: '#112233', width: 2 }, radius: 8 };

let session: StudioSession;
let shapes: NodeId[];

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

function restyle(id: NodeId, style: NodeStyle) {
	session.editor.store.commit({ label: 'Restyle', operations: [setNodeField(id, 'style', style)] });
}

function readNode(id: NodeId) {
	return session.editor.document.nodes[id];
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
	for (const x of [300, 600, 900]) insertShape(session.editor, 'rectangle', { x, y: 300 });
	shapes = Object.keys(session.editor.document.nodes).filter((id) => readNode(id).type === 'shape');
	restyle(shapes[0], CARD);
	session.editor.selection.replace([shapes[0]]);
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('style presets', () => {
	it('keep linked elements in sync and leave adjusted ones alone', async () => {
		const [source, follower, adjusted] = shapes;
		const picker = page.getByRole('combobox', { name: 'Style', exact: true });
		expect(session.commands.get('apply-last-style-preset')?.unavailableReason?.()).toBe(
			'Create or apply a style first.'
		);
		await page.getByRole('button', { name: 'Create style from selection' }).click();
		await expect.element(picker).toHaveDisplayValue('Style 1');
		await page.getByRole('textbox', { name: 'Name', exact: true }).fill('Card');
		await userEvent.keyboard('{Enter}');
		const [preset] = readStylePresets(session.editor.document);
		expect(preset).toMatchObject({ name: 'Card', style: CARD });

		session.editor.selection.replace([follower, adjusted]);
		await expect.element(picker).toHaveDisplayValue('No style');
		await picker.selectOptions('Card');
		expect(readNode(follower)).toMatchObject({ style: CARD, stylePreset: preset.id });
		expect(readNode(adjusted)).toMatchObject({ style: CARD, stylePreset: preset.id });

		restyle(adjusted, { ...CARD, radius: 24 });
		restyle(source, { ...CARD, border: { color: '#aa0000', width: 4 } });
		session.editor.selection.replace([source]);
		await expect.element(picker).toHaveDisplayValue('Card (modified)');
		await page.getByRole('button', { name: 'Update style from selection' }).click();
		await expect.element(picker).toHaveDisplayValue('Card');
		const updated = { ...CARD, border: { color: '#aa0000', width: 4 } };
		expect(readNode(follower).style).toEqual(updated);
		expect(readNode(adjusted).style).toEqual({ ...CARD, radius: 24 });

		session.editor.selection.replace([adjusted]);
		await expect.element(picker).toHaveDisplayValue('Card (modified)');
		await page.getByRole('button', { name: 'Reset to style' }).click();
		await expect.element(picker).toHaveDisplayValue('Card');
		expect(readNode(adjusted).style).toEqual(updated);

		await page.getByRole('tab', { name: 'Document' }).click();
		await expect.element(page.getByText('Used by 3 elements')).toBeVisible();
		await page.getByRole('button', { name: 'Delete Card' }).click();
		await expect
			.element(page.getByText('No styles yet. Select an element and create a style from it.'))
			.toBeVisible();
		expect(shapes.map((id) => readNode(id).stylePreset)).toEqual([undefined, undefined, undefined]);
		expect(readNode(follower).style).toEqual(updated);

		session.editor.store.undo();
		await expect.element(page.getByText('Used by 3 elements')).toBeVisible();
		expect(shapes.map((id) => readNode(id).stylePreset)).toEqual([preset.id, preset.id, preset.id]);

		session.editor.selection.replace([follower]);
		session.commands.run('detach-style-preset');
		expect(readNode(follower)).not.toHaveProperty('stylePreset');
		session.commands.run('apply-last-style-preset');
		expect(readNode(follower).stylePreset).toBe(preset.id);
	});
});
