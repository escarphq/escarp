// SPDX-License-Identifier: AGPL-3.0-only

export const STUDIO_PATH = '/studio';
export const EDIT_PATH = '/edit';

function isWithin(path: string, pathname: string): boolean {
	return pathname === path || pathname.startsWith(`${path}/`);
}

function decodePath(pathname: string): string {
	try {
		return decodeURI(pathname);
	} catch {
		return pathname;
	}
}

export function isStudioPath(pathname: string): boolean {
	return isWithin(STUDIO_PATH, pathname) || isWithin(STUDIO_PATH, decodePath(pathname));
}

export function isEditorPath(pathname: string): boolean {
	return (
		isStudioPath(pathname) ||
		isWithin(EDIT_PATH, pathname) ||
		isWithin(EDIT_PATH, decodePath(pathname))
	);
}

export function toEditPath(studioPath: string): string {
	return studioPath.replace(STUDIO_PATH, EDIT_PATH);
}
