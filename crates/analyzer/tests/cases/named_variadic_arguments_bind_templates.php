<?php

declare(strict_types=1);

/**
 * @template A
 */
class NamedVariadicHolder
{
    /**
     * @param A ...$values
     */
    public function __construct(mixed ...$values)
    {
        echo count($values);
    }
}

/**
 * @template T
 *
 * @extends NamedVariadicHolder<list<T>>
 */
final class NamedVariadicListHolder extends NamedVariadicHolder {}

/**
 * @param NamedVariadicListHolder<int|string> $holder
 */
function named_variadic_take_holder(NamedVariadicListHolder $holder): void
{
    echo $holder::class;
}

/**
 * @template T
 *
 * @param T ...$values
 *
 * @return list<T>
 */
function named_variadic_collect(mixed ...$values): array
{
    return array_values($values);
}

/**
 * @param list<int|string> $values
 */
function named_variadic_take_list(array $values): void
{
    echo count($values);
}

function named_variadic_arguments_bind_templates(): void
{
    named_variadic_take_holder(new NamedVariadicListHolder(ints: [1], strings: ['a']));
    named_variadic_take_list(named_variadic_collect(first: 1, second: 'x'));

    // @mago-expect analysis:duplicate-named-argument
    named_variadic_collect(first: 1, first: 2);
}
