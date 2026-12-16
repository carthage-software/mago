<?php

declare(strict_types=1);

interface ShadowParent {}

final class ShadowA implements ShadowParent
{
    public function onlyA(): int
    {
        return 1;
    }
}

final class ShadowB implements ShadowParent
{
    public function onlyB(): int
    {
        return 1;
    }
}

/**
 * @template T of ShadowA|ShadowB
 */
abstract class ShadowBox
{
    /** @var T */
    public mixed $value;

    /**
     * @template T of ShadowA|ShadowB
     *
     * @param T $x
     *
     * @return T
     */
    abstract public function pick(ShadowA|ShadowB $x): ShadowA|ShadowB;

    /**
     * @template T of ShadowA|ShadowB
     *
     * @param T $x
     *
     * @return (T is ShadowA ? ShadowA : ShadowB)
     */
    abstract public function cond(ShadowA|ShadowB $x): ShadowA|ShadowB;
}

/**
 * @param ShadowBox<ShadowB> $box
 */
function shadow_test(ShadowBox $box, ShadowA $a, ShadowB $b): int
{
    return $box->pick($a)->onlyA() + $box->pick($b)->onlyB() + $box->cond($a)->onlyA() + $box->value->onlyB();
}
