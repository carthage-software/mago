<?php

declare(strict_types=1);

namespace MethodResultsKeptAcrossBranches;

use RuntimeException;

final class Item {}

final class Box
{
    private null|Item $item = null;

    /** @mutation-free */
    public function get(): null|Item
    {
        return $this->item;
    }

    public function reset(): bool
    {
        $this->item = null;

        return true;
    }

    /** @throws RuntimeException */
    public function fail(): never
    {
        $this->item = null;

        throw new RuntimeException('failed');
    }
}

final class Tag
{
    /** @mutation-free */
    public function name(): string
    {
        return 'tag';
    }
}

final class Bag
{
    /** @var array<string, Tag> */
    public array $tags = [];
}

function through_leaving_if(Box $box, bool $flag): Item
{
    if ($box->get() === null) { return new Item(); }
    if ($flag) { $box->reset(); return new Item(); }
    return $box->get();
}

function through_leaving_else_if(Box $box, int $number): Item
{
    if ($box->get() === null) { return new Item(); }
    if ($number === 1) { echo 1; } elseif ($number === 2) { $box->reset(); return new Item(); }
    return $box->get();
}

function through_leaving_case(Box $box, int $number): Item
{
    if ($box->get() === null) { return new Item(); }
    switch ($number) { case 1: $box->reset(); return new Item(); case 2: echo 2; break; default: echo 3; }
    return $box->get();
}

/** @throws RuntimeException */
function through_leaving_arm(Box $box, int $number): Item
{
    if ($box->get() === null) { return new Item(); }
    $result = match ($number) { 1 => $box->fail(), default => 2 };
    echo $result;
    return $box->get();
}

/** @throws RuntimeException */
function through_leaving_ternary(Box $box, bool $flag): Item
{
    if ($box->get() === null) { return new Item(); }
    $result = $flag ? $box->fail() : 2;
    echo $result;
    return $box->get();
}

/** @throws RuntimeException */
function through_leaving_operand(Box $box, bool $flag): Item
{
    if ($box->get() === null) { return new Item(); }
    $flag || $box->fail();
    return $box->get();
}

/** @param list<int> $numbers */
function through_quiet_loop(Box $box, array $numbers): Item
{
    if ($box->get() === null) { return new Item(); }
    $sum = 0;
    foreach ($numbers as $number) { if ($number === 1) { continue; } if ($number === 5) { break; } $sum += $number; }
    echo $sum;
    return $box->get();
}

/** @param list<int> $numbers */
function inside_quiet_loop(Box $box, array $numbers): Item
{
    if ($box->get() === null) { return new Item(); }
    $last = new Item();
    foreach ($numbers as $number) { if ($number === 1) { continue; } $last = $box->get(); }
    return $last;
}

/** @param list<int> $numbers */
function through_returning_loop(Box $box, array $numbers): Item
{
    if ($box->get() === null) { return new Item(); }
    foreach ($numbers as $number) { if ($number === 1) { $box->reset(); return new Item(); } }
    return $box->get();
}

function through_quiet_try(Box $box): Item
{
    if ($box->get() === null) { return new Item(); }
    try { echo 1; } catch (RuntimeException) { echo 2; } finally { echo 3; }
    return $box->get();
}

function through_leaving_try(Box $box, bool $flag): Item
{
    if ($box->get() === null) { return new Item(); }
    try { if ($flag) { $box->reset(); return new Item(); } echo 1; } finally { echo 3; }
    return $box->get();
}

function through_leaving_catch(Box $box): Item
{
    if ($box->get() === null) { return new Item(); }
    try { echo 1; } catch (RuntimeException) { $box->reset(); return new Item(); }
    return $box->get();
}

function through_instanceof(Box $box, object $other): Item
{
    if ($box->get() === null) { return new Item(); }
    if ($other instanceof Box) { echo 1; } else { echo 2; }
    return $box->get();
}

function through_condition(Box $box, bool $flag, bool $other): Item
{
    if ($box->get() === null) { return new Item(); }
    if ($other && $flag) { echo 1; }
    return $box->get();
}

/** @param list<Box> $boxes */
function of_each_target(array $boxes): Item
{
    foreach ($boxes as $box) { if ($box->get() === null) { continue; } return $box->get(); }
    return new Item();
}

function through_while(Box $box, int $count): Item
{
    if ($box->get() === null) { return new Item(); }
    while ($count > 0) { $count--; if ($count === 3) { break; } }
    return $box->get();
}

function element_of_a_remembered_result_may_be_missing(Bag $bag, string $id, bool $flag): int
{
    if ($flag && isset($bag->tags[$id]) && $bag->tags[$id]->name() === 'tag') { echo 1; }
    if (isset($bag->tags[$id])) { return 1; }
    return 0;
}

function redundant_check_is_reported_once(Tag $tag): int
{
    // @mago-expect analysis:redundant-condition
    if (is_string($tag->name())) { return 1; }
    return 0;
}
