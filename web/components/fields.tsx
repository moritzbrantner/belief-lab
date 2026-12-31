"use client";

import { Field, FieldLabel } from "@moritzbrantner/ui/components/stable/field";
import { Input } from "@moritzbrantner/ui/components/stable/input";
import {
  NativeSelect,
  NativeSelectOptGroup,
  NativeSelectOption,
} from "@moritzbrantner/ui/components/stable/native-select";
import { Textarea } from "@moritzbrantner/ui/components/stable/textarea";
import { type ComponentProps, type ReactNode, type Ref, useId } from "react";

type Labelled = { label: string; className?: string };
/** `onValue` is undefined while nothing could keep the input: the field is then disabled and takes none. */
type Text = Labelled & { value: string; onValue: ((value: string) => void) | undefined };

function Labelled({
  label,
  className,
  id,
  children,
}: Labelled & { id: string; children: ReactNode }) {
  return (
    <Field className={className}>
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
      {children}
    </Field>
  );
}

export type Option = readonly [value: string, label: string];

const choices = (options: readonly Option[]) =>
  options.map(([option, text]) => (
    <NativeSelectOption key={option} value={option}>
      {text}
    </NativeSelectOption>
  ));

export function SelectField({
  label,
  className,
  value,
  onValue,
  options,
  groups = [],
  ...rest
}: Text & {
  options: readonly Option[];
  groups?: readonly (readonly [label: string, options: readonly Option[]])[];
} & Omit<ComponentProps<"select">, "size">) {
  const id = useId();
  return (
    <Labelled {...{ label, className, id }}>
      <NativeSelect
        {...rest}
        id={id}
        className="w-full"
        value={value}
        disabled={rest.disabled || !onValue}
        onChange={onValue && ((event) => onValue(event.currentTarget.value))}
      >
        {choices(options)}
        {groups.map(([group, members]) => (
          <NativeSelectOptGroup key={group} label={group}>
            {choices(members)}
          </NativeSelectOptGroup>
        ))}
      </NativeSelect>
    </Labelled>
  );
}

export function MultiSelectField({
  label,
  className,
  value,
  onValue,
  options,
}: Labelled & { value: string[]; onValue(value: string[]): void; options: readonly Option[] }) {
  const id = useId();
  return (
    <Labelled {...{ label, className, id }}>
      <select
        id={id}
        multiple
        size={4}
        className="w-full rounded-md border border-input bg-transparent p-2 text-sm"
        value={value}
        onChange={(event) =>
          onValue([...event.currentTarget.selectedOptions].map((option) => option.value))
        }
      >
        {options.map(([option, text]) => (
          <option key={option} value={option}>
            {text}
          </option>
        ))}
      </select>
    </Labelled>
  );
}

export function TextField({
  label,
  className,
  value,
  onValue,
  ...rest
}: Text & ComponentProps<"input">) {
  const id = useId();
  return (
    <Labelled {...{ label, className, id }}>
      <Input
        autoComplete="off"
        {...rest}
        id={id}
        value={value}
        disabled={rest.disabled || !onValue}
        onChange={onValue && ((event) => onValue(event.currentTarget.value))}
      />
    </Labelled>
  );
}

export function ScoreField(props: Text) {
  return <TextField type="number" min={0} max={1} step={0.01} placeholder="Unknown" {...props} />;
}

export function AreaField({
  label,
  className,
  value,
  onValue,
  ...rest
}: Text & ComponentProps<"textarea">) {
  const id = useId();
  return (
    <Labelled {...{ label, className, id }}>
      <Textarea
        spellCheck={false}
        {...rest}
        id={id}
        value={value}
        disabled={rest.disabled || !onValue}
        onChange={onValue && ((event) => onValue(event.currentTarget.value))}
      />
    </Labelled>
  );
}

export function JsonField(props: Text & ComponentProps<"textarea">) {
  return (
    <AreaField
      rows={12}
      {...props}
      className="[&_textarea]:field-sizing-fixed [&_textarea]:max-h-96 [&_textarea]:font-mono [&_textarea]:text-xs"
    />
  );
}

/** Disabled while `onFile` is undefined, as the fields above. */
export function FileField({
  label,
  className,
  onFile,
}: Labelled & { onFile: ((file: File) => void) | undefined }) {
  const id = useId();
  return (
    <Labelled {...{ label, className, id }}>
      <Input
        id={id}
        type="file"
        className="pointer-coarse:h-10"
        accept=".json,application/json"
        disabled={!onFile}
        onChange={
          onFile &&
          ((event) => {
            const file = event.currentTarget.files?.[0];
            event.currentTarget.value = "";
            if (file) onFile(file);
          })
        }
      />
    </Labelled>
  );
}

/** Extra detail that stays closed until someone wants it. */
export function Details(props: {
  summary: ReactNode;
  children: ReactNode;
  open?: boolean;
  ref?: Ref<HTMLDetailsElement>;
}) {
  return (
    <details ref={props.ref} open={props.open} className="min-w-0">
      <summary className="cursor-pointer py-2.5 font-medium">{props.summary}</summary>
      <div className="grid min-w-0 gap-3 pt-2">{props.children}</div>
    </details>
  );
}

export function Json({ id, value }: { id?: string; value: string }) {
  return (
    <pre
      id={id}
      className="max-h-96 overflow-auto rounded-md border bg-muted p-3 text-xs wrap-anywhere whitespace-pre-wrap"
    >
      {value}
    </pre>
  );
}

/** One line of feedback after every action. */
export function Status({ children, failed }: { children: ReactNode; failed?: boolean }) {
  return (
    <p
      role="status"
      data-error={failed}
      className={failed ? "wrap-anywhere text-destructive" : "wrap-anywhere"}
    >
      {children}
    </p>
  );
}
