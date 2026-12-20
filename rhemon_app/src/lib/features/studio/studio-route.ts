// SPDX-License-Identifier: AGPL-3.0-only

export const STUDIO_PATH = '/studio';

function isWithinStudio(pathname: string): boolean {
	return pathname === STUDIO_PATH || pathname.startsWith(`${STUDIO_PATH}/`);
}

function decodePath(pathname: string): string {
	try {
		return decodeURI(pathname);
	} catch {
		return pathname;
	}
}

export function isStudioPath(pathname: string): boolean {
	return isWithinStudio(pathname) || isWithinStudio(decodePath(pathname));
}
