<?php

declare(strict_types=1);

namespace Shop;

/** @template T */
interface Paginator
{
    /** @return list<T> */
    public function items(): array;

    /** @param T $item */
    public function add(mixed $item): void;
}

/** @template T */
interface Pager
{
    /** @return list<T> */
    public function items(): array;
}

/** @template T of int|string */
interface Cell
{
    /** @return T */
    public function get(): int|string;
}

/** @template T */
abstract class Proxy
{
    /**
     * @param list<mixed> $arguments
     * @return T
     */
    abstract public function __call(string $name, array $arguments): mixed;
}

interface Adapter {}

/**
 * @param Paginator<int>|Adapter $source
 * @return list<int>
 */
function after_one_check(Paginator|Adapter $source): array
{
    if ($source instanceof Paginator) {
        return $source->items(); // @mago-expect analysis:less-specific-nested-return-statement
    }

    return [];
}

/**
 * @param Paginator<int>|Adapter $source
 * @return list<int>
 */
function after_two_checks(Paginator|Adapter $source): array
{
    if ($source instanceof Adapter && $source instanceof Paginator) {
        return $source->items(); // @mago-expect analysis:less-specific-nested-return-statement
    }

    return [];
}

/**
 * @param Pager<int>|Adapter $source
 * @return list<int>
 */
function after_two_checks_with_other_names(Pager|Adapter $source): array
{
    if ($source instanceof Adapter && $source instanceof Pager) {
        return $source->items(); // @mago-expect analysis:less-specific-nested-return-statement
    }

    return [];
}

/** @param Paginator<int>|Adapter $source */
function unknown_item(Paginator|Adapter $source): void
{
    if ($source instanceof Paginator) {
        // @mago-expect analysis:mixed-assignment
        foreach ($source->items() as $item) {
            echo gettype($item);
        }
    }
}

/** @param Cell<int>|Adapter $cell */
function template_bound(Cell|Adapter $cell): int
{
    if ($cell instanceof Cell) {
        return $cell->get(); // @mago-expect analysis:invalid-return-statement
    }

    return 0;
}

/** @param Proxy<int>|Adapter $proxy */
function magic_call(Proxy|Adapter $proxy): int
{
    if ($proxy instanceof Proxy) {
        // @mago-expect analysis:non-documented-method(2),mixed-return-statement
        return $proxy->total();
    }

    return 0;
}

/** @param Paginator<int>|Adapter $source */
function argument(Paginator|Adapter $source): void
{
    if ($source instanceof Paginator) {
        $source->add('text'); // @mago-expect analysis:invalid-argument
    }
}
