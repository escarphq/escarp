// SPDX-License-Identifier: AGPL-3.0-only

export function isStudioAvailable(): boolean {
	return import.meta.env.DEV;
}
