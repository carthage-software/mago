<?php

declare(strict_types=1);

final class TraitThisNarrowBox
{
    public static function load(): ?self
    {
        return null;
    }

    public function open(): void
    {
    }
}

interface TraitThisNarrowNamed
{
    public function label(): string;
}

abstract class TraitThisNarrowBase
{
    public function name(): string
    {
        return 'base';
    }

    /**
     * @template T of object
     *
     * @param class-string<T> $class
     *
     * @phpstan-assert =T $value
     */
    public function check(string $class, mixed $value): void
    {
    }
}

trait TraitThisNarrowTrait
{
    public function viaAssert(): string
    {
        assert($this instanceof TraitThisNarrowBase);

        $box = TraitThisNarrowBox::load();
        $this->check(TraitThisNarrowBox::class, $box);
        $box->open();

        return $this->name();
    }

    public function viaCondition(): string
    {
        if ($this instanceof TraitThisNarrowBase) {
            return $this->name();
        }

        return '';
    }

    public function viaEarlyReturn(): string
    {
        if (!$this instanceof TraitThisNarrowBase) {
            return '';
        }

        return $this->name();
    }

    public function viaFinalClass(): string
    {
        if ($this instanceof TraitThisNarrowConcrete) {
            return $this->label();
        }

        return '';
    }
}

final class TraitThisNarrowConcrete extends TraitThisNarrowBase implements TraitThisNarrowNamed
{
    use TraitThisNarrowTrait;

    public function label(): string
    {
        return 'concrete';
    }
}
