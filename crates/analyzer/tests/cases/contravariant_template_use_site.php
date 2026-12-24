<?php

declare(strict_types=1);

/** @template-contravariant T */
interface Sink
{
    /** @param T $value */
    public function put(mixed $value): void;
}

class Animal
{
}

final class Dog extends Animal
{
}

/** @param Sink<int> $sink */
function takes_int_sink(Sink $sink): void
{
}

/** @param Sink<int|string> $sink */
function takes_wide_sink(Sink $sink): void
{
}

/** @param Sink<mixed> $sink */
function takes_mixed_sink(Sink $sink): void
{
}

/** @param Sink<*> $sink */
function takes_any_sink(Sink $sink): void
{
}

/** @param Sink<never> $sink */
function takes_never_sink(Sink $sink): void
{
}

/** @param Sink<Animal> $sink */
function takes_animal_sink(Sink $sink): void
{
}

/** @param Sink<Dog> $sink */
function takes_dog_sink(Sink $sink): void
{
}

/**
 * @param Sink<int> $ints
 * @param Sink<int|string> $wide
 * @param Sink<mixed> $everything
 * @param Sink<*> $unknown
 * @param Sink<Animal> $animals
 * @param Sink<Dog> $dogs
 */
function subtyping(Sink $ints, Sink $wide, Sink $everything, Sink $unknown, Sink $animals, Sink $dogs): void
{
    takes_int_sink($wide);
    takes_int_sink($everything);
    takes_any_sink($ints);
    takes_never_sink($ints);
    takes_never_sink($unknown);
    takes_dog_sink($animals);

    // @mago-expect analysis:possibly-invalid-argument
    takes_wide_sink($ints);
    // @mago-expect analysis:less-specific-nested-argument-type
    takes_mixed_sink($ints);
    // @mago-expect analysis:less-specific-argument
    takes_int_sink($unknown);
    // @mago-expect analysis:less-specific-argument
    takes_animal_sink($dogs);
}

/**
 * @template T
 *
 * @implements Sink<T|int>
 */
final class IntOrAnything implements Sink
{
    public function put(mixed $value): void
    {
    }
}

/**
 * @template T
 *
 * @implements Sink<Sink<T>|int>
 */
final class NestedSink implements Sink
{
    public function put(mixed $value): void
    {
    }
}

/** @param Sink<Sink<int>> $sink */
function takes_nested_sink(Sink $sink): void
{
}

/** @template-contravariant T */
abstract class Base
{
    /** @param T $value */
    abstract public function put(mixed $value): void;
}

/** @extends Base<int> */
final class IntBase extends Base
{
    public function put(mixed $value): void
    {
    }
}

/** @param Base<1|2> $base */
function takes_narrow_base(Base $base): void
{
}

/** @param Base<int|string> $base */
function takes_wide_base(Base $base): void
{
}

function raw_implementations(IntOrAnything $any, NestedSink $nested, IntBase $base): void
{
    takes_int_sink($any);
    takes_narrow_base($base);

    // @mago-expect analysis:less-specific-nested-argument-type
    takes_nested_sink($nested);
    // @mago-expect analysis:possibly-invalid-argument
    takes_wide_base($base);
}

/**
 * @template U
 *
 * @param Sink<U> $sink
 *
 * @return U|null
 */
function drain(Sink $sink): mixed
{
    return null;
}

/**
 * @template U
 *
 * @param Sink<U> $sink
 * @param U $value
 *
 * @return U
 */
function feed(Sink $sink, mixed $value): mixed
{
    $sink->put($value);

    return $value;
}

/**
 * @template U
 *
 * @param Sink<U> $first
 * @param Sink<U> $second
 *
 * @return U|null
 */
function both(Sink $first, Sink $second): mixed
{
    return null;
}

/**
 * @param Sink<int> $ints
 * @param Sink<int|string> $wide
 *
 * @return list<int|null>
 */
function inference(Sink $ints, Sink $wide): array
{
    $one = feed($wide, 1);

    // @mago-expect analysis:invalid-argument
    feed($ints, 'a');

    return [drain($ints), $one, both($ints, $wide), both($wide, $ints)];
}

/** @param Sink<*> $unknown */
function star_projection(Sink $unknown): void
{
    // @mago-expect analysis:possibly-invalid-argument
    $unknown->put(1);
}
