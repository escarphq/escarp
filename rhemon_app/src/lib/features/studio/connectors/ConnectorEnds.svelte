<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { NodeId } from '#lib/features/documents/types.ts';
	import { describeNode, resolveElement } from '../elements/registry.ts';
	import { getStudioSession } from '../session/studio-session.svelte.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import SelectField from '../ui/SelectField.svelte';
	import { isConnector } from './connections.ts';
	import { listEndTargets, reattachConnector, type ConnectorEndName } from './connector-actions.ts';

	interface Props {
		id: NodeId;
	}

	let { id }: Props = $props();

	const { editor } = getStudioSession();

	const ENDS: readonly { end: ConnectorEndName; label: string }[] = [
		{ end: 'from', label: m.studio_connector_from_node() },
		{ end: 'to', label: m.studio_connector_to_node() }
	];

	const connector = $derived.by(() => {
		const node = editor.document.nodes[id];
		return isConnector(node) ? node : undefined;
	});
	const editable = $derived(editor.can(id, 'delete'));

	function labelTarget(target: NodeId): string {
		const node = editor.document.nodes[target];
		const type = resolveElement(node).label;
		const description = describeNode(node, editor.document);
		return description === type ? type : `${type}: ${description}`;
	}

	function listOptions(end: ConnectorEndName) {
		return listEndTargets(editor, id, end).map((value) => ({ value, label: labelTarget(value) }));
	}

	function reattach(end: ConnectorEndName, target: NodeId) {
		editor.store.commit(reattachConnector(editor.document, id, end, { id: target }));
	}
</script>

{#if connector}
	<PanelSection title={m.studio_connector_ends()}>
		{#each ENDS as { end, label } (end)}
			<SelectField
				{label}
				options={listOptions(end)}
				value={connector[end].node}
				disabled={!editable}
				onchange={(target: NodeId) => reattach(end, target)}
			/>
		{/each}
	</PanelSection>
{/if}
