// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { page, userEvent } from 'vitest/browser';
import { generateUuidV7 } from '#lib/features/documents/ids.ts';
import { setFrame, setNodeField } from '#lib/features/documents/operations.ts';
import type { NodeId } from '#lib/features/documents/types.ts';
import { closePage, openPage, query, signInTestAccount } from '#lib/testing/page-harness.ts';
import { FakeDraftServer, FakeLeases, FakeLocalDrafts } from '../drafts/fake-services.ts';
import { createNewDocument } from '../drafts/new-document.ts';
import { openDocument } from '../drafts/open-document.ts';
import { createMedia } from '../media/fake-media.ts';
import { insertFigure } from '../media/figures.ts';
import { setStudioSession, StudioSession } from '../session/studio-session.svelte.ts';
import StudioShell from '../shell/StudioShell.svelte';

vi.mock('$app/state', () => import('#lib/testing/page-state.ts'));

const WINDOW_WIDTH = 1400;
const VIEWPORT_ZOOM = 0.7;
const ROTATION = 25;
const TOLERANCE = 2;
const DRAG_DISTANCE = 40;
const IMAGE_SOURCE =
	'data:image/svg+xml,' +
	encodeURIComponent(
		'<svg xmlns="http://www.w3.org/2000/svg" width="400" height="200">' +
			'<rect width="200" height="200" fill="#ff0000"/><rect x="200" width="200" height="200" fill="#0000ff"/></svg>'
	);

let session: StudioSession;
let figureId: NodeId;

async function openStudio() {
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

function insertImage() {
	const { editor, media } = session;
	const image = createMedia(1, {
		width: 400,
		height: 200,
		variants: [{ name: 'w320', url: IMAGE_SOURCE, width: 400, height: 200 }]
	});
	media.store.absorb([image], media.store.tick());
	const id = insertFigure(editor, image, editor.scope, generateUuidV7);
	if (id === undefined) throw new Error('The image was not inserted');
	editor.store.commit({
		label: 'Place',
		operations: [
			setFrame(id, 'wide', { x: 200, y: 250, width: 400, height: 208, z: 5, rotation: ROTATION })
		]
	});
	figureId = id;
}

async function waitForOverlay() {
	await vi.waitFor(() => {
		query('.crop-layer .window');
	});
}

function measureWindowAgainstImage() {
	const window = query('.crop-layer .window').getBoundingClientRect();
	const image = query(`[data-node-id="${figureId}"] figure > :first-child`).getBoundingClientRect();
	return { window, image };
}

beforeEach(async () => {
	localStorage.clear();
	signInTestAccount();
	await openStudio();
	insertImage();
	await vi.waitFor(() => {
		if (!(query(`[data-node-id="${figureId}"] img`) as HTMLImageElement).complete) {
			throw new Error('The image is loading');
		}
	});
});

afterEach(async () => {
	await closePage();
	localStorage.clear();
});

describe('crop mode', () => {
	it('draws the crop window over the image at any zoom and rotation', async () => {
		const { editor, crop } = session;
		editor.store.commit({
			label: 'Crop',
			operations: [setNodeField(figureId, 'crop', { x: 0.25, y: 0.25, width: 0.5, height: 0.5 })]
		});
		editor.viewport.zoomAt({ x: 0, y: 0 }, VIEWPORT_ZOOM);
		await vi.waitFor(() => expect(editor.boxes.get(figureId)?.rotation).toBe(ROTATION));

		session.startCrop(figureId);
		await waitForOverlay();

		await vi.waitFor(() => {
			const { window, image } = measureWindowAgainstImage();
			expect(Math.abs(window.left - image.left)).toBeLessThan(TOLERANCE);
			expect(Math.abs(window.top - image.top)).toBeLessThan(TOLERANCE);
			expect(Math.abs(window.width - image.width)).toBeLessThan(TOLERANCE);
			expect(Math.abs(window.height - image.height)).toBeLessThan(TOLERANCE);
		});
		expect(crop.active).toBe(true);
	});

	it('applies a keyboard crop as one undo step and cancels with Escape', async () => {
		const { editor } = session;
		const before = editor.store.undoLabel;

		session.startCrop(figureId);
		await waitForOverlay();
		await vi.waitFor(() =>
			expect(document.activeElement?.classList.contains('crop-layer')).toBe(true)
		);
		await userEvent.keyboard('{Escape}');
		expect(session.crop.active).toBe(false);
		expect(editor.document.nodes[figureId].crop).toBeUndefined();
		expect(editor.store.undoLabel).toBe(before);

		session.startCrop(figureId);
		await waitForOverlay();
		await vi.waitFor(() =>
			expect(document.activeElement?.classList.contains('crop-layer')).toBe(true)
		);
		await userEvent.keyboard('++{ArrowRight}{Enter}');
		expect(session.crop.active).toBe(false);
		const crop = editor.document.nodes[figureId].crop as { x: number; width: number };
		expect(crop.width).toBeLessThan(1);
		expect(crop.x).toBeGreaterThan(0);
		expect(editor.store.undoLabel).toBe('Crop image');

		editor.store.undo();
		expect(editor.document.nodes[figureId].crop).toBeUndefined();
		expect(editor.store.undoLabel).toBe(before);
	});

	it('moves the visible part when the window is dragged', async () => {
		const { crop } = session;
		session.startCrop(figureId);
		await waitForOverlay();
		await userEvent.keyboard('{+}{+}{+}');
		const start = { ...crop.crop };
		const target = query('.crop-layer .window');
		const { width, height } = target.getBoundingClientRect();
		const middle = { x: width / 2, y: height / 2 };

		await userEvent.dragAndDrop(page.elementLocator(target), page.elementLocator(target), {
			sourcePosition: middle,
			targetPosition: { x: middle.x + DRAG_DISTANCE, y: middle.y }
		});

		expect(crop.crop.x).toBeGreaterThan(start.x);
		expect(crop.crop.width).toBeCloseTo(start.width);
	});

	it('starts cropping on a double click on the image and caption editing on the caption', async () => {
		const { editor } = session;
		editor.store.commit({
			label: 'Caption',
			operations: [
				setNodeField(figureId, 'caption', [{ type: 'text', text: 'A caption' }]),
				setFrame(figureId, 'wide', { x: 200, y: 250, width: 400, height: 260, z: 5 })
			]
		});
		await vi.waitFor(() => query(`[data-node-id="${figureId}"] figcaption`));
		const viewport = query('.viewport');
		const doubleClickAt = async (element: HTMLElement) => {
			const bounds = element.getBoundingClientRect();
			const origin = viewport.getBoundingClientRect();
			await userEvent.dblClick(page.elementLocator(viewport), {
				position: {
					x: bounds.left + bounds.width / 2 - origin.left,
					y: bounds.top + bounds.height / 2 - origin.top
				}
			});
		};

		await doubleClickAt(query(`[data-node-id="${figureId}"] figure > :first-child`));
		expect(session.crop.active).toBe(true);
		expect(editor.textEdit).toBeUndefined();

		session.crop.finish(false);
		await doubleClickAt(query(`[data-node-id="${figureId}"] figcaption`));
		expect(session.crop.active).toBe(false);
		expect(editor.textEdit?.id).toBe(figureId);
	});
});
