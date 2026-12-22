// SPDX-License-Identifier: AGPL-3.0-only

const SINGLE_KEY_SHORTCUTS_KEY = 'rhemon-studio-single-key-shortcuts';

export function readSingleKeyShortcuts(): boolean {
	try {
		return localStorage.getItem(SINGLE_KEY_SHORTCUTS_KEY) !== 'off';
	} catch {
		return true;
	}
}

export function storeSingleKeyShortcuts(enabled: boolean) {
	try {
		localStorage.setItem(SINGLE_KEY_SHORTCUTS_KEY, enabled ? 'on' : 'off');
	} catch (error) {
		console.warn('The Studio shortcut setting could not be stored.', error);
	}
}

const LAYER_VIEW_KEY = 'rhemon-studio-layer-view';

export type LayerView = 'reading' | 'stacking';

export function readLayerView(): LayerView {
	try {
		return localStorage.getItem(LAYER_VIEW_KEY) === 'stacking' ? 'stacking' : 'reading';
	} catch {
		return 'reading';
	}
}

export function storeLayerView(view: LayerView) {
	try {
		localStorage.setItem(LAYER_VIEW_KEY, view);
	} catch (error) {
		console.warn('The Studio layer view could not be stored.', error);
	}
}
