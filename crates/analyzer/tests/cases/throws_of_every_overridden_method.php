<?php

declare(strict_types=1);

namespace ThrowsOfEveryOverriddenMethod;

final class First extends \Exception {}

final class Second extends \Exception {}

final class Third extends \Exception {}

interface Throwing
{
    /** @throws \Exception */
    public function f(): void;
}

interface Silent
{
    /** @throws void */
    public function f(): void;
}

final class ThrowingThenSilent implements Throwing, Silent
{
    public function f(): void
    {
        throw new \Exception(); // @mago-expect analysis:unhandled-thrown-type
    }
}

final class SilentThenThrowing implements Silent, Throwing
{
    public function f(): void
    {
        throw new \Exception(); // @mago-expect analysis:unhandled-thrown-type
    }
}

interface FirstOrSecond
{
    /**
     * @throws First
     * @throws Second
     */
    public function g(int $n): void;
}

interface SecondOrThird
{
    /**
     * @throws Second
     * @throws Third
     */
    public function g(int $n): void;
}

final class OnlySecondFits implements FirstOrSecond, SecondOrThird
{
    public function g(int $n): void
    {
        if ($n === 1) {
            throw new First(); // @mago-expect analysis:unhandled-thrown-type
        }

        if ($n === 2) {
            throw new Second();
        }

        throw new Third(); // @mago-expect analysis:unhandled-thrown-type
    }
}

interface Undocumented
{
    public function g(int $n): void;
}

final class UndocumentedAllowsAll implements FirstOrSecond, Undocumented
{
    public function g(int $n): void
    {
        throw new First();
    }
}

interface LeftMarker extends \Throwable {}

interface RightMarker extends \Throwable {}

final class Both extends \Exception implements LeftMarker, RightMarker {}

interface ThrowsLeft
{
    /** @throws LeftMarker */
    public function h(): void;
}

interface ThrowsRight
{
    /** @throws RightMarker */
    public function h(): void;
}

final class ThrowsBothMarkers implements ThrowsLeft, ThrowsRight
{
    public function h(): void
    {
        throw new Both();
    }
}

interface Wide
{
    /** @throws \Exception */
    public function i(): void;
}

interface Narrow extends Wide
{
    /** @throws First */
    public function i(): void;
}

final class NearestContract implements Narrow
{
    public function i(): void
    {
        throw new First();
    }
}

interface Widened extends Narrow
{
    /** @throws \Exception */
    public function i(): void;
}

final class NearestContractWins implements Widened
{
    public function i(): void
    {
        throw new Second();
    }
}

/**
 * @template E of \Throwable
 */
interface Generic
{
    /** @throws E */
    public function j(): void;
}

interface FirstOnly
{
    /** @throws First */
    public function j(): void;
}

/**
 * @implements Generic<Second>
 */
final class GenericContract implements FirstOnly, Generic
{
    public function j(): void
    {
        throw new First(); // @mago-expect analysis:unhandled-thrown-type
    }
}

/**
 * @implements Generic<First>
 */
final class GenericContractFits implements FirstOnly, Generic
{
    public function j(): void
    {
        throw new First();
    }
}

abstract class SilentParent implements Throwing
{
    /** @throws void */
    public function f(): void {}
}

final class ParentContractWins extends SilentParent
{
    public function f(): void
    {
        throw new \Exception(); // @mago-expect analysis:unhandled-thrown-type
    }
}

final class OwnContract implements Throwing, Silent
{
    /** @throws \Exception */
    public function f(): void
    {
        throw new \Exception();
    }
}

abstract class InheritsBoth implements FirstOrSecond, SecondOrThird
{
    public function g(int $n): void {}
}

final class ThroughAnUndocumentedParent extends InheritsBoth
{
    public function g(int $n): void
    {
        if ($n === 2) {
            throw new Second();
        }

        throw new First(); // @mago-expect analysis:unhandled-thrown-type
    }
}

final class DocumentedLikeItsParents implements Throwing, Silent
{
    /** @inheritDoc */
    public function f(): void {}
}

/**
 * @throws void
 */
function calls(SilentThenThrowing $a, ThrowingThenSilent $b, DocumentedLikeItsParents $c): void
{
    $a->f();
    $b->f();
    $c->f();
}

function calls_only_second(OnlySecondFits $only): void
{
    try {
        $only->g(1);
    } catch (Second) {
    }
}

interface StringArgument
{
    /**
     * @param non-empty-string $value
     *
     * @throws First
     */
    public function k(string $value): void;
}

interface NumericArgument
{
    /**
     * @param numeric-string $value
     *
     * @throws Second
     */
    public function k(string $value): void;
}

final class DifferentDocumentation implements StringArgument, NumericArgument
{
    public function k(string $value): void
    {
        throw new First(); // @mago-expect analysis:unhandled-thrown-type
    }
}
