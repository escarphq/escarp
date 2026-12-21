<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { MAX_ALT_LENGTH } from '#lib/features/documents/limits.ts';
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';
	import { changeConnectorAlt, type ConnectorStore } from './connector-actions.ts';

	interface Props {
		id: NodeId;
		node: DocumentNode;
		store: Pick<ConnectorStore, 'document' | 'commit'>;
	}

	let { id, node, store }: Props = $props();

	const alt = $derived(typeof node.alt === 'string' ? node.alt : '');
</script>

<PanelSection
	title={m.studio_inspector_accessibility()}
	note={alt === '' ? m.studio_connector_note_decorative() : m.studio_connector_note_described()}
>
	<TextField
		label={m.studio_inspector_alt_text()}
		value={alt}
		multiline
		maxlength={MAX_ALT_LENGTH}
		placeholder={m.studio_connector_alt_placeholder()}
		oncommit={(value: string) => store.commit(changeConnectorAlt(store.document, id, value.trim()))}
	/>
</PanelSection>
