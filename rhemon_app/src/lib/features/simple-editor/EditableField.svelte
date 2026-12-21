<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { untrack, type Snippet } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { getContentDirection } from '#lib/features/documents/content-language.ts';
	import { describeField, getSimpleEditor, type EditTarget } from './simple-editor.svelte.ts';

	interface Props {
		target: EditTarget;
		label: string;
		placeholder: string;
		empty: boolean;
		multiline?: boolean;
		class: string;
		children: Snippet;
	}

	let {
		target,
		label,
		placeholder,
		empty,
		multiline = false,
		class: className,
		children
	}: Props = $props();

	const simple = getSimpleEditor();

	const key = $derived(describeField(target));
	const language = $derived(simple.session.language);
	const direction = $derived(getContentDirection(language));
	const active = $derived(simple.isActive(target));
	const emptyWhileEditing = $derived.by(() => {
		const doc = simple.textEditor?.state.doc;
		if (!doc) return empty;
		if (doc.content.size === 0) return true;
		const [only] = doc.childCount === 1 ? [doc.child(0)] : [];
		return only?.type.name === 'paragraph' && only.content.size === 0;
	});

	const mountEditor: Attachment<HTMLElement> = (mount) =>
		untrack(() => {
			const unmount = simple.mountEditor(mount);
			mount.setAttribute('aria-label', label);
			return unmount;
		});

	function handleMousedown(event: MouseEvent) {
		if (event.button !== 0) return;
		event.preventDefault();
		simple.activate(target, { point: { x: event.clientX, y: event.clientY } });
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key !== 'Enter') return;
		event.preventDefault();
		simple.activate(target);
	}
</script>

{#if active}
	<div
		{@attach mountEditor}
		class={['simple-field', 'editing', className]}
		lang={language}
		dir={direction}
		data-placeholder={placeholder}
		data-empty={emptyWhileEditing ? '' : undefined}
	></div>
{:else}
	<div
		class={['simple-field', className]}
		role="textbox"
		tabindex="0"
		aria-label={label}
		aria-multiline={multiline}
		lang={language}
		dir={direction}
		data-edit-field={key}
		data-placeholder={placeholder}
		data-empty={empty ? '' : undefined}
		onmousedown={handleMousedown}
		onfocus={() => simple.handleFieldFocus(target)}
		onkeydown={handleKeydown}
	>
		{@render children()}
	</div>
{/if}
