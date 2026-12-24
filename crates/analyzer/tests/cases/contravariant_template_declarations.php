<?php

declare(strict_types=1);

/** @template-contravariant T */
interface Sink
{
    /** @param T $value */
    public function put(mixed $value): void;
}

/** @template-covariant T */
interface Source
{
    /** @return T */
    public function get(): mixed;
}

/** @template T */
interface Inv
{
    /** @param T $value */
    public function put(mixed $value): void;
}

/** @template-contravariant T */
interface Positions
{
    /** @return Sink<T> */
    public function sink(): Sink;

    /** @return Closure(T): void */
    public function consumer(): Closure;

    /** @param Closure(): T $producer */
    public function pull(Closure $producer): void;

    /** @param Source<T> $source */
    public function drain(Source $source): void;

    /** @param Sink<Sink<T>> $sinks */
    public function nested(Sink $sinks): void;

    /** @param class-string<T>|null $class */
    public function open(?string $class): void;
}

/** @template-contravariant T */
final class Comparator
{
    /** @param Closure(T, T): int $compare */
    public function __construct(
        public readonly Closure $compare,
    ) {}

    /** @param T $value */
    private function remember(mixed $value): mixed
    {
        return $value;
    }

    /** @param T $value */
    public function isAfter(mixed $value): bool
    {
        return $this->remember($value) !== null;
    }
}

/**
 * @template-contravariant T
 * @extends Sink<T>
 */
interface ContravariantChild extends Sink {}

/**
 * @template T
 * @extends Sink<T>
 */
interface InvariantChild extends Sink {}

/** @template-contravariant T */
interface MethodTemplates
{
    /**
     * @template U of T
     * @param U $value
     * @return U
     */
    public function same(mixed $value): mixed;

    /**
     * @template U of Source<T>
     * @param U $source
     */
    public function pass(Source $source): void;
}

/** @template-covariant T */
interface CovariantUsesSinks
{
    /** @param Sink<T> $sink */
    public function drainTo(Sink $sink): void;

    /** @return Sink<Sink<T>> */
    public function sinks(): Sink;

    /** @return class-string<T> */
    public function make(): string;
}

/** @template-contravariant T */
interface BadReturn
{
    // @mago-expect analysis:invalid-template-parameter
    /** @return T */
    public function get(): mixed;
}

/** @template-contravariant T */
interface BadSourceReturn
{
    // @mago-expect analysis:invalid-template-parameter
    /** @return Source<T> */
    public function get(): Source;
}

/** @template-contravariant T */
interface BadSinkParam
{
    // @mago-expect analysis:invalid-template-parameter
    /** @param Sink<T> $sink */
    public function put(Sink $sink): void;
}

/** @template-contravariant T */
interface BadNested
{
    // @mago-expect analysis:invalid-template-parameter
    /** @return Sink<Sink<T>> */
    public function sinks(): Sink;
}

/** @template-contravariant T */
interface BadInvariant
{
    // @mago-expect analysis:invalid-template-parameter
    /** @param Inv<T> $inv */
    public function put(Inv $inv): void;
}

/** @template-contravariant T */
interface BadCallableParameter
{
    // @mago-expect analysis:invalid-template-parameter
    /** @param Closure(T): void $consumer */
    public function each(Closure $consumer): void;
}

/** @template-contravariant T */
interface BadCallableReturn
{
    // @mago-expect analysis:invalid-template-parameter
    /** @return Closure(): T */
    public function producer(): Closure;
}

/** @template-contravariant T */
interface BadClassString
{
    // @mago-expect analysis:invalid-template-parameter
    /** @return class-string<T> */
    public function class(): string;
}

/** @template-contravariant T */
interface BadByReference
{
    // @mago-expect analysis:invalid-template-parameter
    /** @param T $value */
    public function swap(mixed &$value): void;
}

/** @template-contravariant T */
interface BadParamOut
{
    // @mago-expect analysis:invalid-template-parameter
    /** @param-out T $value */
    public function fill(mixed &$value): void;
}

/** @template-contravariant T */
interface BadAssertion
{
    // @mago-expect analysis:invalid-template-parameter
    /** @psalm-assert-if-true T $value */
    public function accepts(mixed $value): bool;
}

/** @template-contravariant T */
interface BadBound
{
    // @mago-expect analysis:invalid-template-parameter
    /**
     * @template U of Sink<T>
     * @param U $sink
     */
    public function put(Sink $sink): void;
}

/** @template-contravariant T */
final class BadReadonly
{
    /** @param T $value */
    public function __construct(
        // @mago-expect analysis:invalid-template-parameter
        public readonly mixed $value,
    ) {}
}

/** @template-contravariant T */
final class BadWritable
{
    // @mago-expect analysis:invalid-template-parameter
    /** @var Closure(T): void */
    public Closure $consumer;

    /** @param Closure(T): void $consumer */
    public function __construct(Closure $consumer)
    {
        $this->consumer = $consumer;
    }
}

/** @template-contravariant T */
abstract class BadProtected
{
    // @mago-expect analysis:invalid-template-parameter
    /** @var Closure(T): void */
    protected Closure $consumer;
}

// @mago-expect analysis:invalid-template-parameter
/**
 * @template-contravariant T
 * @extends Source<T>
 */
interface BadExtendsSource extends Source {}

// @mago-expect analysis:invalid-template-parameter
/**
 * @template-contravariant T
 * @extends Inv<T>
 */
interface BadExtendsInvariant extends Inv {}

// @mago-expect analysis:invalid-template-parameter
/**
 * @template-covariant T
 * @extends Sink<T>
 */
interface BadExtendsCovariant extends Sink {}

/** @template-covariant T */
interface BadCovariantSinkReturn
{
    // @mago-expect analysis:invalid-template-parameter
    /** @return Sink<T> */
    public function sink(): Sink;
}
