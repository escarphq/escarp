// SPDX-License-Identifier: AGPL-3.0-only

import { describe, expect, it } from 'vitest';
import { CommandRegistry, formatShortcut, matchesShortcut, type Keystroke } from './commands.ts';

function stroke(key: string, overrides: Partial<Keystroke> = {}): Keystroke {
	return {
		key,
		code: '',
		ctrlKey: false,
		metaKey: false,
		shiftKey: false,
		altKey: false,
		...overrides
	};
}

describe('matchesShortcut', () => {
	it('maps the modifier to Ctrl or Cmd depending on the platform', () => {
		const undo = { key: 'z', mod: true };

		expect(matchesShortcut(stroke('z', { ctrlKey: true }), undo, false)).toBe(true);
		expect(matchesShortcut(stroke('z', { metaKey: true }), undo, true)).toBe(true);
		expect(matchesShortcut(stroke('z', { metaKey: true }), undo, false)).toBe(false);
	});

	it('requires the exact modifiers and matches shifted keys by code', () => {
		const front = { key: ']', code: 'BracketRight', mod: true, shift: true };

		expect(
			matchesShortcut(
				stroke('}', { code: 'BracketRight', ctrlKey: true, shiftKey: true }),
				front,
				false
			)
		).toBe(true);
		expect(
			matchesShortcut(stroke(']', { code: 'BracketRight', ctrlKey: true }), front, false)
		).toBe(false);
		expect(
			matchesShortcut(
				stroke('Z', { ctrlKey: true, shiftKey: true }),
				{ key: 'z', mod: true, shift: true },
				false
			)
		).toBe(true);
	});
});

describe('CommandRegistry', () => {
	it('runs available commands only and finds them by keystroke', () => {
		let runs = 0;
		let available = false;
		const registry = new CommandRegistry(
			[
				{
					id: 'delete',
					label: 'Delete',
					shortcuts: [{ key: 'delete' }, { key: 'backspace' }],
					isAvailable: () => available,
					run: () => (runs += 1)
				}
			],
			false,
			() => false
		);

		registry.run('delete');
		available = true;
		registry.run('delete');

		expect(runs).toBe(1);
		expect(registry.findByKeystroke(stroke('Backspace'))?.id).toBe('delete');
		expect(registry.findByKeystroke(stroke('Backspace', { ctrlKey: true }))).toBeUndefined();
		expect(registry.describe('delete')).toBe('Delete (Delete)');
	});

	it('pauses commands that change the document while a gesture is active', () => {
		const runs: string[] = [];
		let gesturing = true;
		const registry = new CommandRegistry(
			[
				{
					id: 'undo',
					label: 'Undo',
					changesDocument: true,
					isAvailable: () => true,
					run: () => runs.push('undo')
				},
				{ id: 'zoom', label: 'Zoom', isAvailable: () => true, run: () => runs.push('zoom') }
			],
			false,
			() => gesturing
		);

		registry.run('undo');
		registry.run('zoom');
		expect(runs).toEqual(['zoom']);
		expect(registry.get('undo')?.isAvailable()).toBe(false);

		gesturing = false;
		registry.run('undo');
		expect(runs).toEqual(['zoom', 'undo']);
	});

	it('switches off character shortcuts but keeps those with Ctrl, Cmd or Alt', () => {
		let enabled = false;
		const registry = new CommandRegistry(
			[
				{
					id: 'tool-rectangle',
					label: 'Rectangle',
					shortcuts: [{ key: 'r' }],
					isAvailable: () => true,
					run: () => {}
				},
				{
					id: 'panel-layers',
					label: 'Layers',
					shortcuts: [{ key: '1', alt: true }],
					isAvailable: () => true,
					run: () => {}
				},
				{
					id: 'nudge-left',
					label: 'Nudge left',
					shortcuts: [{ key: 'arrowleft' }],
					isAvailable: () => true,
					run: () => {}
				},
				{
					id: 'save',
					label: 'Save',
					shortcuts: [{ key: 's', mod: true }],
					isAvailable: () => true,
					run: () => {}
				}
			],
			false,
			() => false,
			{ isCharacterShortcutEnabled: () => enabled }
		);

		expect(registry.findByKeystroke(stroke('r'))).toBeUndefined();
		expect(registry.shortcut('tool-rectangle')).toBeUndefined();
		expect(registry.findByKeystroke(stroke('1', { altKey: true }))?.id).toBe('panel-layers');
		expect(registry.findByKeystroke(stroke('ArrowLeft'))?.id).toBe('nudge-left');
		expect(registry.findByKeystroke(stroke('s', { ctrlKey: true }))?.id).toBe('save');

		enabled = true;
		expect(registry.findByKeystroke(stroke('r'))?.id).toBe('tool-rectangle');
		expect(registry.shortcut('tool-rectangle')).toBe('R');
	});

	it('shows shortcuts the browser handles itself but never takes their keystroke', () => {
		const copy = {
			id: 'copy',
			label: 'Copy',
			shortcuts: [{ key: 'c', mod: true, native: true }],
			isAvailable: () => true,
			run: () => {}
		};
		const registry = new CommandRegistry([copy], false, () => false);

		expect(registry.shortcut('copy')).toBe('Ctrl+C');
		expect(registry.findByKeystroke(stroke('c', { ctrlKey: true }))).toBeUndefined();
	});

	it('restores focus after commands that ask for it', () => {
		let restored = 0;
		const registry = new CommandRegistry(
			[
				{
					id: 'delete',
					label: 'Delete',
					restoresFocus: true,
					isAvailable: () => true,
					run: () => {}
				},
				{ id: 'zoom', label: 'Zoom', isAvailable: () => true, run: () => {} }
			],
			false,
			() => false,
			{ restoreFocus: () => (restored += 1) }
		);

		registry.run('zoom');
		registry.run('delete');
		expect(restored).toBe(1);
	});

	it('formats shortcuts for both platforms', () => {
		const redo = { key: 'z', mod: true, shift: true };

		expect(formatShortcut(redo, false)).toBe('Ctrl+Shift+Z');
		expect(formatShortcut(redo, true)).toBe('⌘⇧Z');
	});
});
