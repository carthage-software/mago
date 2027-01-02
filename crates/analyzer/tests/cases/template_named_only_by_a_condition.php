<?php

declare(strict_types=1);

class ConditionNamed {}

final class ConditionNamedChild extends ConditionNamed {}

final class ConditionNamedOther {}

interface ConditionNamedContainer
{
    /**
     * @template T of object
     *
     * @return ($id is class-string<T> ? T : object)
     */
    public function get(string $id): object;

    /**
     * @template T
     *
     * @return ($id is class-string<T> ? T : mixed)
     */
    public function find(string $id): mixed;

    /**
     * @template T of ConditionNamed
     *
     * @return ($id is not class-string<T> ? null : T)
     */
    public function bounded(string $id): ?ConditionNamed;

    /**
     * @template T
     *
     * @return ($values is list<T> ? T : null)
     */
    public function item(mixed $values): mixed;
}

function condition_named_class(ConditionNamedContainer $container): ConditionNamedOther
{
    return $container->get(ConditionNamedOther::class);
}

function condition_named_without_a_bound(ConditionNamedContainer $container): ConditionNamedOther
{
    return $container->find(ConditionNamedOther::class);
}

function condition_named_union(
    ConditionNamedContainer $container,
    bool $flag,
): ConditionNamedOther|ConditionNamedChild {
    return $container->get($flag ? ConditionNamedOther::class : ConditionNamedChild::class);
}

function condition_named_negated(ConditionNamedContainer $container): ConditionNamedChild
{
    return $container->bounded(ConditionNamedChild::class);
}

function condition_named_outside_the_bound(ConditionNamedContainer $container): null
{
    return $container->bounded(ConditionNamedOther::class);
}

/**
 * @param list<int> $values
 */
function condition_named_item(ConditionNamedContainer $container, array $values): int
{
    return $container->item($values);
}

/**
 * @template U of object
 *
 * @param class-string<U> $class
 *
 * @return U
 */
function condition_named_from_a_template(ConditionNamedContainer $container, string $class): object
{
    return $container->get($class);
}

function condition_named_any_string(ConditionNamedContainer $container, string $id): object
{
    return $container->get($id);
}
