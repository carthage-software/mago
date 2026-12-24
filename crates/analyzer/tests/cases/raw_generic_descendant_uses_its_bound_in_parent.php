<?php

declare(strict_types=1);

/**
 * @template T
 */
class RawDescendantEnvelope
{
    /** @var list<T> */
    public array $items = [];
}

/**
 * @template T of object
 */
class RawDescendantHandler
{
    /** @var list<T> */
    public array $items = [];
}

class RawDescendantFoo
{
}

class RawDescendantBar
{
}

/**
 * @template T of RawDescendantFoo
 *
 * @extends RawDescendantHandler<RawDescendantEnvelope<T>>
 */
class RawDescendantFooHandler extends RawDescendantHandler
{
}

/**
 * @template T of RawDescendantBar
 *
 * @extends RawDescendantHandler<RawDescendantEnvelope<T>>
 */
class RawDescendantBarHandler extends RawDescendantHandler
{
}

/**
 * @param RawDescendantHandler<RawDescendantEnvelope<RawDescendantFoo>> $handler
 */
function raw_descendant_take_foo(RawDescendantHandler $handler): void
{
}

function raw_generic_descendant_uses_its_bound_in_parent(mixed $object): void
{
    if ($object instanceof RawDescendantFooHandler) {
        raw_descendant_take_foo($object);
    }

    if ($object instanceof RawDescendantBarHandler) {
        // @mago-expect analysis:invalid-argument
        raw_descendant_take_foo($object);
    }
}
