<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import { resolveTableEditor } from '../table/session-table-editor.ts';
	import TableStructureSection from '../table/TableStructureSection.svelte';
	import CaptionSection from './CaptionSection.svelte';

	interface Props {
		id: NodeId;
		node: DocumentNode;
	}

	let { id, node }: Props = $props();

	const session = getStudioSession();

	const table = $derived(resolveTableEditor(session, id));
</script>

<TableStructureSection
	{table}
	editing={session.tableEditor?.id === id}
	onedit={() => session.startTableEdit(id)}
	onfinish={() => session.finishTableEdit()}
/>
<CaptionSection {id} {node} />
