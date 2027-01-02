<?php

declare(strict_types=1);

interface Marked
{
    public function mark(): int;
}

class Base {}

class Child extends Base implements Countable, Marked
{
    public string $name = 'child';

    public function save(): void {}

    public function __invoke(): int
    {
        return 1;
    }

    public function count(): int
    {
        return 3;
    }

    public function mark(): int
    {
        return 4;
    }
}

final class Closed extends Base {}

function count_after_method_exists(Base $value): int
{
    return method_exists($value, 'save') && $value instanceof Countable ? count($value) : 0;
}

function count_after_two_method_exists(Base $value): int
{
    return method_exists($value, 'save') && method_exists($value, 'mark') && $value instanceof Countable
        ? count($value)
        : 0;
}

function count_after_property_exists(Base $value): int
{
    return property_exists($value, 'name') && $value instanceof Countable ? count($value) : 0;
}

function count_after_isset(Base $value): int
{
    return isset($value->name) && $value instanceof Countable ? count($value) : 0;
}

function count_after_is_callable(Base $value): int
{
    return is_callable($value) && $value instanceof Countable ? count($value) : 0;
}

/**
 * @template T of object
 *
 * @param T&Marked $value
 */
function count_marked_template(object $value): int
{
    return $value instanceof Countable ? count($value) : $value->mark();
}

function takes_closure(Closure $value): int
{
    $value('closure');

    return 7;
}

/**
 * @param callable-object(string): int $value
 */
function closure_with_a_signature(object $value): int
{
    return $value instanceof Closure ? takes_closure($value) : $value('object');
}

function closed_after_method_exists(Base $value): int
{
    // @mago-expect analysis:impossible-condition
    // @mago-expect analysis:redundant-logical-operation
    return method_exists($value, 'save') && $value instanceof Closed ? 1 : 0;
}

echo count_after_method_exists(new Child());
echo count_after_two_method_exists(new Child());
echo count_after_property_exists(new Child());
echo count_after_isset(new Child());
echo count_after_is_callable(new Child());
echo count_marked_template(new Child());
echo closure_with_a_signature(strlen(...));
echo closed_after_method_exists(new Child()), "\n";
