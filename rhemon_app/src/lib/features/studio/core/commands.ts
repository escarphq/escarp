// SPDX-License-Identifier: AGPL-3.0-only

export interface Shortcut {
	key: string;
	code?: string;
	mod?: boolean;
	shift?: boolean;
	alt?: boolean;
}

export interface Command {
	id: string;
	label: string;
	shortcuts?: readonly Shortcut[];
	whileTyping?: boolean;
	changesDocument?: boolean;
	restoresFocus?: boolean;
	isAvailable: () => boolean;
	unavailableReason?: () => string | undefined;
	isActive?: () => boolean;
	run: () => void;
}

export interface Keystroke {
	key: string;
	code: string;
	ctrlKey: boolean;
	metaKey: boolean;
	shiftKey: boolean;
	altKey: boolean;
}

const APPLE_PLATFORM_PATTERN = /Mac|iPhone|iPad/;

const KEY_NAMES: Readonly<Record<string, string>> = {
	arrowleft: '←',
	arrowright: '→',
	arrowup: '↑',
	arrowdown: '↓',
	delete: 'Delete',
	backspace: 'Backspace',
	escape: 'Esc'
};

export function isApplePlatform(): boolean {
	return typeof navigator !== 'undefined' && APPLE_PLATFORM_PATTERN.test(navigator.userAgent);
}

export function matchesShortcut(stroke: Keystroke, shortcut: Shortcut, apple: boolean): boolean {
	const mod = apple ? stroke.metaKey : stroke.ctrlKey;
	return (
		mod === Boolean(shortcut.mod) &&
		stroke.shiftKey === Boolean(shortcut.shift) &&
		stroke.altKey === Boolean(shortcut.alt) &&
		(stroke.key.toLowerCase() === shortcut.key || stroke.code === shortcut.code)
	);
}

export function isCharacterShortcut(shortcut: Shortcut): boolean {
	return !shortcut.mod && !shortcut.alt && shortcut.key.length === 1;
}

export function formatShortcut(shortcut: Shortcut, apple: boolean): string {
	const parts: string[] = [];
	if (shortcut.mod) parts.push(apple ? '⌘' : 'Ctrl');
	if (shortcut.shift) parts.push(apple ? '⇧' : 'Shift');
	if (shortcut.alt) parts.push(apple ? '⌥' : 'Alt');
	parts.push(KEY_NAMES[shortcut.key] ?? shortcut.key.toUpperCase());
	return parts.join(apple ? '' : '+');
}

function pauseDuringGesture(command: Command, isGestureActive: () => boolean): Command {
	return {
		...command,
		isAvailable: () => !isGestureActive() && command.isAvailable(),
		unavailableReason: () =>
			isGestureActive() ? 'Finish the current gesture first.' : command.unavailableReason?.()
	};
}

function restoreFocusAfterRun(command: Command, restoreFocus: () => void): Command {
	return {
		...command,
		run: () => {
			command.run();
			restoreFocus();
		}
	};
}

export interface CommandRegistryOptions {
	isCharacterShortcutEnabled?: () => boolean;
	restoreFocus?: () => void;
}

export class CommandRegistry {
	readonly #commands = new Map<string, Command>();
	readonly #apple: boolean;
	readonly #isCharacterShortcutEnabled: () => boolean;

	constructor(
		commands: readonly Command[],
		apple: boolean,
		isGestureActive: () => boolean,
		options: CommandRegistryOptions = {}
	) {
		const { restoreFocus, isCharacterShortcutEnabled = () => true } = options;
		for (const command of commands) {
			const paused = command.changesDocument
				? pauseDuringGesture(command, isGestureActive)
				: command;
			this.#commands.set(
				command.id,
				command.restoresFocus && restoreFocus ? restoreFocusAfterRun(paused, restoreFocus) : paused
			);
		}
		this.#apple = apple;
		this.#isCharacterShortcutEnabled = isCharacterShortcutEnabled;
	}

	#listActiveShortcuts(command: Command | undefined): readonly Shortcut[] {
		const enabled = this.#isCharacterShortcutEnabled();
		return (command?.shortcuts ?? []).filter(
			(shortcut) => enabled || !isCharacterShortcut(shortcut)
		);
	}

	get(id: string): Command | undefined {
		return this.#commands.get(id);
	}

	run(id: string) {
		const command = this.#commands.get(id);
		if (command?.isAvailable()) command.run();
	}

	shortcut(id: string): string | undefined {
		const [shortcut] = this.#listActiveShortcuts(this.#commands.get(id));
		return shortcut ? formatShortcut(shortcut, this.#apple) : undefined;
	}

	describe(id: string): string {
		const command = this.#commands.get(id);
		if (!command) return '';
		const [shortcut] = this.#listActiveShortcuts(command);
		return shortcut ? `${command.label} (${formatShortcut(shortcut, this.#apple)})` : command.label;
	}

	findByKeystroke(stroke: Keystroke): Command | undefined {
		for (const command of this.#commands.values()) {
			if (
				this.#listActiveShortcuts(command).some((shortcut) =>
					matchesShortcut(stroke, shortcut, this.#apple)
				)
			) {
				return command;
			}
		}
		return undefined;
	}
}
