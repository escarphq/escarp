// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { closePage, openPage, signInTestAccount } from '#lib/testing/page-harness.ts';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import type { ConnectorNode, NodeId } from '#lib/features/documents/types.ts';
import { insertShape } from '../canvas/actions.ts';
import type { Point } from '../canvas/geometry.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;
const LEFT = { x: 300, y: 300 };
const RIGHT = { x: 800, y: 420 };

const canvas = page.getByRole('application', { name: 'Canvas' });

let session: StudioSession;
let left: NodeId;
let right: NodeId;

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

function toCanvas(design: Point): Point {
	const { x, y } = session.editor.toScreen(design);
	return { x: Math.round(x), y: Math.round(y) };
}

async function drag(from: Point, to: Point) {
	await userEvent.dragAndDrop(canvas, canvas, {
		sourcePosition: toCanvas(from),
		targetPosition: toCanvas(to)
	});
}

function listConnectors(): [NodeId, ConnectorNode][] {
	return Object.entries(session.editor.document.nodes).filter(
		(entry): entry is [NodeId, ConnectorNode] => entry[1].type === 'connector'
	);
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openShell();
	left = placeShape('ellipse', LEFT);
	right = placeShape('rectangle', RIGHT);
	session.editor.selection.clear();
	await vi.waitFor(() => expect(session.editor.boxes.has(right)).toBe(true));
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('connector tool', () => {
	it('connects two elements by dragging, edits the line and takes every step back', async () => {
		(canvas.element() as HTMLElement).focus();
		await userEvent.keyboard('l');
		expect(session.tool).toBe('connector');
		await drag(LEFT, RIGHT);

		expect(session.tool).toBe('select');
		const [[id, connector]] = listConnectors();
		expect([connector.from.node, connector.to.node]).toEqual([left, right]);
		expect(session.editor.selectedIds).toEqual([id]);
		await expect.element(page.getByRole('treeitem', { name: /Ellipse → Rectangle/ })).toBeVisible();

		await page.getByRole('radio', { name: 'Elbow' }).click();
		await page.getByRole('combobox', { name: 'Start', exact: true }).selectOptions('Circle');
		expect(listConnectors()[0][1]).toMatchObject({ route: 'elbow', start: 'circle' });

		(canvas.element() as HTMLElement).focus();
		await userEvent.keyboard('{Control>}zzz{/Control}');
		expect(listConnectors()).toEqual([]);
	});

	it('is left with Escape without creating anything', async () => {
		(canvas.element() as HTMLElement).focus();
		await userEvent.keyboard('l{Escape}');
		expect(session.tool).toBe('select');
		await drag(LEFT, { x: LEFT.x + 40, y: LEFT.y });
		expect(listConnectors()).toEqual([]);
	});
});

describe('Connect', () => {
	it('joins the two selected elements from the keyboard', async () => {
		session.editor.selection.replace([left, right]);
		(canvas.element() as HTMLElement).focus();
		await userEvent.keyboard('{Shift>}L{/Shift}');
		expect(listConnectors()).toHaveLength(1);
		await userEvent.keyboard('{Delete}');
		expect(listConnectors()).toEqual([]);
	});

	it('moves an end from the inspector without a pointer', async () => {
		const third = placeShape('rectangle', { x: 800, y: 700 });
		session.editor.selection.replace([left, right]);
		(canvas.element() as HTMLElement).focus();
		await userEvent.keyboard('{Shift>}L{/Shift}');
		const [[id]] = listConnectors();
		const ends = page.getByRole('combobox', { name: 'Ends at' });
		await expect.element(ends).toHaveValue(right);
		await ends.selectOptions(third);

		expect(listConnectors()).toEqual([[id, expect.objectContaining({ to: { node: third } })]]);
		await expect.element(page.getByRole('combobox', { name: 'Starts at' })).toHaveValue(left);
		await expect
			.element(
				page.getByRole('combobox', { name: 'Starts at' }).getByRole('option', { name: /Ellipse/ })
			)
			.toBeInTheDocument();
	});
});
