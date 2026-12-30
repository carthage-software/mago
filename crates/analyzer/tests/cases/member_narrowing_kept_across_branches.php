<?php

declare(strict_types=1);

namespace MemberNarrowingKeptAcrossBranches;

use RuntimeException;

final class Item {}

final class Box
{
    public null|Item $item = null;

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

function through_leaving_if(Box $box, bool $flag): Item
{
    if ($box->item === null) { return new Item(); }
    if ($flag) { $box->reset(); return new Item(); }
    return $box->item;
}

function through_leaving_else_if(Box $box, int $number): Item
{
    if ($box->item === null) { return new Item(); }
    if ($number === 1) { echo 1; } elseif ($number === 2) { $box->reset(); return new Item(); }
    return $box->item;
}

function through_leaving_case(Box $box, int $number): Item
{
    if ($box->item === null) { return new Item(); }
    switch ($number) { case 1: $box->reset(); return new Item(); case 2: echo 2; break; default: echo 3; }
    return $box->item;
}

/** @throws RuntimeException */
function through_leaving_arm(Box $box, int $number): Item
{
    if ($box->item === null) { return new Item(); }
    $result = match ($number) { 1 => $box->fail(), default => 2 };
    echo $result;
    return $box->item;
}

/** @throws RuntimeException */
function through_leaving_ternary(Box $box, bool $flag): Item
{
    if ($box->item === null) { return new Item(); }
    $result = $flag ? $box->fail() : 2;
    echo $result;
    return $box->item;
}

/** @throws RuntimeException */
function through_leaving_operand(Box $box, bool $flag): Item
{
    if ($box->item === null) { return new Item(); }
    $flag || $box->fail();
    return $box->item;
}

/** @param list<int> $numbers */
function through_quiet_loop(Box $box, array $numbers): Item
{
    if ($box->item === null) { return new Item(); }
    $sum = 0;
    foreach ($numbers as $number) { if ($number === 1) { continue; } if ($number === 5) { break; } $sum += $number; }
    echo $sum;
    return $box->item;
}

/** @param list<int> $numbers */
function inside_quiet_loop(Box $box, array $numbers): Item
{
    if ($box->item === null) { return new Item(); }
    $last = new Item();
    foreach ($numbers as $number) { if ($number === 1) { continue; } $last = $box->item; }
    return $last;
}

/** @param list<int> $numbers */
function through_returning_loop(Box $box, array $numbers): Item
{
    if ($box->item === null) { return new Item(); }
    foreach ($numbers as $number) { if ($number === 1) { $box->reset(); return new Item(); } }
    return $box->item;
}

function through_quiet_try(Box $box): Item
{
    if ($box->item === null) { return new Item(); }
    try { echo 1; } catch (RuntimeException) { echo 2; } finally { echo 3; }
    return $box->item;
}

function through_leaving_try(Box $box, bool $flag): Item
{
    if ($box->item === null) { return new Item(); }
    try { if ($flag) { $box->reset(); return new Item(); } echo 1; } finally { echo 3; }
    return $box->item;
}

function through_leaving_catch(Box $box): Item
{
    if ($box->item === null) { return new Item(); }
    try { echo 1; } catch (RuntimeException) { $box->reset(); return new Item(); }
    return $box->item;
}

function through_instanceof(Box $box, object $other): Item
{
    if ($box->item === null) { return new Item(); }
    if ($other instanceof Box) { echo 1; } else { echo 2; }
    return $box->item;
}

function through_condition(Box $box, bool $flag, bool $other): Item
{
    if ($box->item === null) { return new Item(); }
    if ($other && $flag) { echo 1; }
    return $box->item;
}

/** @param list<Box> $boxes */
function of_each_target(array $boxes): Item
{
    foreach ($boxes as $box) { if ($box->item === null) { continue; } return $box->item; }
    return new Item();
}

function through_while(Box $box, int $count): Item
{
    if ($box->item === null) { return new Item(); }
    while ($count > 0) { $count--; if ($count === 3) { break; } }
    return $box->item;
}
