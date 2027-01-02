<?php

declare(strict_types=1);

interface WideHook
{
    public int|string $wide { get; }
}

interface NarrowHook extends WideHook
{
    public int $wide { get; }
}

abstract class NamesBoth implements WideHook, NarrowHook
{
    public function read(): int
    {
        return $this->wide;
    }
}

abstract class NamesWide implements WideHook {}

abstract class AddsNarrow extends NamesWide implements NarrowHook
{
    public function read(): int
    {
        return $this->wide;
    }
}

interface ReadableHook
{
    public int $value { get; }
}

interface WritableHook
{
    public int $value { set; }
}

interface ReadWriteHook extends ReadableHook, WritableHook {}

abstract class ReadWriteModel implements ReadableHook, WritableHook
{
    public function swap(): int
    {
        $this->value = 3;

        return $this->value;
    }
}

function swap_interface(ReadWriteHook $object): int
{
    $object->value = 1;

    return $object->value;
}

function swap_intersection(ReadableHook&WritableHook $object): int
{
    $object->value = 1;

    return $object->value;
}

function swap_reversed_intersection(WritableHook&ReadableHook $object): int
{
    $object->value = 1;

    return $object->value;
}

function write_readable(ReadableHook $object): void
{
    $object->value = 1; // @mago-expect analysis:invalid-property-write
}

function read_writable(WritableHook $object): int
{
    return $object->value; // @mago-expect analysis:invalid-property-read,never-return
}
