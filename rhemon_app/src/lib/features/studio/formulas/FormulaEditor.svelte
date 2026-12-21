<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { MAX_ALT_LENGTH, MAX_FORMULA_LENGTH } from '#lib/features/documents/limits.ts';
	import type { DocumentNode, NodeId } from '#lib/features/documents/types.ts';
	import { m } from '#lib/paraglide/messages.js';
	import PanelSection from '../ui/PanelSection.svelte';
	import TextField from '../ui/TextField.svelte';
	import {
		readFormulaSource,
		setFormulaDescription,
		setFormulaSource,
		type FormulaStore
	} from './formula-actions.ts';
	import FormulaSource from './FormulaSource.svelte';

	interface Props {
		id: NodeId;
		node: DocumentNode;
		store: FormulaStore;
		disabled?: boolean;
		onleave?: () => void;
	}

	const SOURCE_ROWS = 4;

	let { id, node, store, disabled = false, onleave }: Props = $props();

	const alt = $derived(typeof node.alt === 'string' ? node.alt : '');

	function handleKeydown(event: KeyboardEvent) {
		if (event.key !== 'Escape' || !onleave) return;
		event.preventDefault();
		event.stopPropagation();
		onleave();
	}
</script>

<PanelSection title={m.studio_element_formula()}>
	<FormulaSource
		tex={readFormulaSource(store.document, id)}
		display="block"
		maxlength={MAX_FORMULA_LENGTH}
		rows={SOURCE_ROWS}
		{disabled}
		oninput={(text: string) => setFormulaSource(store, id, text)}
		onkeydown={handleKeydown}
	/>
</PanelSection>
<PanelSection title={m.studio_inspector_accessibility()} note={m.studio_formula_description_note()}>
	<TextField
		label={m.studio_formula_description()}
		value={alt}
		multiline
		maxlength={MAX_ALT_LENGTH}
		placeholder={m.studio_formula_description_placeholder()}
		{disabled}
		oncommit={(text: string) => setFormulaDescription(store, id, text)}
	/>
</PanelSection>
