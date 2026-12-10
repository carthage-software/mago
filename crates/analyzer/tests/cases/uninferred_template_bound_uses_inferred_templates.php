<?php

declare(strict_types=1);

/**
 * @template TKey of key-of<TArr>
 * @template TArr of array<string, int>
 *
 * @param TArr $array
 *
 * @return TKey
 *
 * @throws LogicException
 */
function uninferred_bound_key_of(array $array): mixed
{
    throw new LogicException('irrelevant');
}

/**
 * @template TKey of key-of<TMid>
 * @template TMid of TArr
 * @template TArr of array<string, int>
 *
 * @param TArr $array
 *
 * @return TKey
 *
 * @throws LogicException
 */
function uninferred_bound_chain(array $array): mixed
{
    throw new LogicException('irrelevant');
}

/**
 * @template A of object
 * @template B of A
 *
 * @param A $value
 *
 * @return list<B>
 *
 * @throws LogicException
 */
function uninferred_bound_subtypes(object $value): array
{
    throw new LogicException('irrelevant');
}

/** @param 'a' $key */
function uninferred_bound_takes_a(string $key): void {}

/** @param list<stdClass> $values */
function uninferred_bound_takes_objects(array $values): void {}

/** @throws LogicException */
function uninferred_template_bound_uses_inferred_templates(): void
{
    uninferred_bound_takes_a(uninferred_bound_key_of(['a' => 1]));
    uninferred_bound_takes_a(uninferred_bound_chain(['a' => 1]));
    uninferred_bound_takes_objects(uninferred_bound_subtypes(new stdClass()));
}
