// SPDX-License-Identifier: AGPL-3.0-only

import type { AssetId } from '#lib/features/documents/types.ts';

const MEDIA_TYPE = 'application/x-rhemon-media';
const FILES_TYPE = 'Files';

export type TransferKind = 'files' | 'media';

export function findTransferKind(transfer: DataTransfer | null): TransferKind | undefined {
	if (transfer?.types.includes(MEDIA_TYPE)) return 'media';
	return transfer?.types.includes(FILES_TYPE) ? 'files' : undefined;
}

export function writeMediaTransfer(transfer: DataTransfer, id: AssetId) {
	transfer.setData(MEDIA_TYPE, id);
	transfer.effectAllowed = 'copy';
}

export function readMediaTransfer(transfer: DataTransfer): AssetId {
	return transfer.getData(MEDIA_TYPE);
}

export function refuseFileDrop(event: DragEvent) {
	if (event.defaultPrevented || findTransferKind(event.dataTransfer) !== 'files') return;
	event.preventDefault();
	if (event.dataTransfer) event.dataTransfer.dropEffect = 'none';
}
