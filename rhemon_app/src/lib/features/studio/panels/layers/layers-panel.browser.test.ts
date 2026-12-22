// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { Transaction } from '#lib/features/documents/operations.ts';
import { buildDocumentTree } from '#lib/features/documents/tree.ts';
import type { Frame, Frames, NodeId } from '#lib/features/documents/types.ts';
import { groupSelection, insertShape } from '../../canvas/actions.ts';
import { FrameRelocation } from '../../canvas/container-frames.ts';
import type { Point } from '../../canvas/geometry.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../../drafts/fake-services.ts';
import { createNewDocument } from '../../drafts/new-document.ts';
import { openDocument } from '../../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../../session/studio-session.svelte.ts';
import StudioShell from '../../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;

const canvas = page.getByRole('application', { name: 'Canvas' });
const layerTree = page.getByRole('tree', { name: 'Layers' });

let session: StudioSession;
let group: NodeId;
let square: NodeId;
let sun: NodeId;
let block: NodeId;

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

function placeShape(kind: 'rectangle' | 'ellipse', center: Point): NodeId {
	insertShape(session.editor, kind, center);
	return session.editor.selection.ids[0];
}

function rootChildren(): unknown {
	const { document } = session.editor;
	return document.nodes[document.root].children;
}

function documentFrame(id: NodeId): Frame | undefined {
	const { document } = session.editor;
	return new FrameRelocation(document, buildDocumentTree(document)).toDocumentFrame(id, 'wide');
}

function row(name: RegExp) {
	return layerTree.getByRole('treeitem', { name });
}

async function pressOnRow(name: RegExp, keys: string) {
	(row(name).element() as HTMLElement).focus();
	await userEvent.keyboard(keys);
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
	square = placeShape('rectangle', { x: 300, y: 400 });
	await vi.waitFor(() => expect(session.editor.selectedIds).toEqual([square]));
	groupSelection(session.editor);
	group = session.editor.selection.ids[0];
	sun = placeShape('ellipse', { x: 700, y: 400 });
	block = placeShape('rectangle', { x: 300, y: 650 });
	session.editor.selection.clear();
	await vi.waitFor(() => expect(session.editor.boxes.has(block)).toBe(true));
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('layer tree keyboard', () => {
	it('moves, renames and locks layers and announces blocked moves', async () => {
		const before = documentFrame(sun);
		await pressOnRow(/^Ellipse/, '{Alt>}{Shift>}{ArrowRight}{/Shift}{/Alt}');
		expect(session.editor.document.nodes[group].children).toEqual([square, sun]);
		const inside = documentFrame(sun);
		expect(Math.abs(inside!.x - before!.x)).toBeLessThanOrEqual(1);
		expect(Math.abs(inside!.y - before!.y)).toBeLessThanOrEqual(1);

		await pressOnRow(/^Ellipse/, '{Alt>}{Shift>}{ArrowLeft}{/Shift}{/Alt}');
		expect((rootChildren() as NodeId[]).slice(1)).toEqual([group, sun, block]);

		await pressOnRow(/^Ellipse/, '{F2}');
		await userEvent.keyboard('{Control>}a{/Control}Sun{Enter}');
		expect(session.editor.document.nodes[sun].name).toBe('Sun');
		await expect.element(row(/^Sun/)).toHaveFocus();

		await userEvent.keyboard('{Control>}{Shift>}L{/Shift}{/Control}');
		expect(session.editor.document.nodes[sun].locked).toBe(true);
		await expect.element(row(/^Sun.*locked/)).toBeVisible();

		const locked = session.editor.document;
		await userEvent.keyboard('{Alt>}{Shift>}{ArrowUp}{/Shift}{/Alt}');
		expect(session.editor.document).toBe(locked);
		await expect.element(page.getByRole('status').getByText(/^Locked\./)).toBeVisible();
	});
});

describe('layer tree dragging', () => {
	it('changes the reading order and moves into groups in the reading view', async () => {
		await userEvent.dragAndDrop(row(/^Rectangle.*/).last(), row(/^Group/));

		expect(session.editor.document.nodes[group].children).toEqual([square, block]);
		expect(rootChildren()).not.toContain(block);
		expect((session.editor.document.nodes[block].frames as Frames).wide?.z).toBe(1);
	});

	it('changes only the stacking in the stacking view and refuses other groups', async () => {
		await page.getByRole('radio', { name: 'Stacking' }).click();
		const order = rootChildren();
		const title = (order as NodeId[])[0];
		const frontRow = row(/^Rectangle/).first();
		const titleRow = layerTree.getByRole('treeitem').nth(5);
		await expect.element(titleRow).toHaveAttribute('data-layer-id', title);

		await userEvent.dragAndDrop(titleRow, frontRow, { targetPosition: { x: 40, y: 2 } });
		expect(rootChildren()).toEqual(order);
		await expect
			.element(layerTree.getByRole('treeitem').nth(1))
			.toHaveAttribute('data-layer-id', title);

		const stacked = session.editor.document;
		await userEvent.dragAndDrop(row(/^Rectangle/).last(), row(/^Ellipse/));
		expect(session.editor.document).toBe(stacked);
		expect(localStorage.getItem('rhemon-studio-layer-view')).toBe('stacking');
	});
});

describe('canvas dragging', () => {
	it('changes frames only and never the reading order', async () => {
		const commits: Transaction[] = [];
		const commit = session.editor.store.commit.bind(session.editor.store);
		vi.spyOn(session.editor.store, 'commit').mockImplementation((transaction, options) => {
			commits.push(transaction);
			return commit(transaction, options);
		});
		const order = rootChildren();
		const start = session.editor.toScreen({ x: 700, y: 400 });
		const end = session.editor.toScreen({ x: 500, y: 200 });

		await userEvent.dragAndDrop(canvas, canvas, {
			sourcePosition: { x: Math.round(start.x), y: Math.round(start.y) },
			targetPosition: { x: Math.round(end.x), y: Math.round(end.y) }
		});

		expect(commits.length).toBeGreaterThan(0);
		expect(commits.flatMap(({ operations }) => operations.map(({ type }) => type))).not.toContain(
			'moveNode'
		);
		expect(rootChildren()).toEqual(order);
	});
});
