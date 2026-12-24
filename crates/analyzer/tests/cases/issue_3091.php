<?php

declare(strict_types=1);

abstract class CallableArrayGuardDad
{
    /**
     * @throws LogicException
     */
    public function resolveField(string $langcode): mixed
    {
        if (!method_exists($this, 'resolve')) {
            throw new LogicException('Missing resolve().');
        }

        return [$this, 'resolve']($langcode);
    }

    public function buildField(): mixed
    {
        if (method_exists($this, 'build')) {
            $callable = [$this, 'build'];

            return $callable();
        }

        return null;
    }
}

final class CallableArrayGuardKid extends CallableArrayGuardDad
{
    protected function resolve(string $langcode): string
    {
        return $langcode;
    }

    protected function build(): string
    {
        return 'built';
    }

    // @mago-expect analysis:unused-method
    private function genuinelyUnused(): void {}
}

final class CallableArrayGuardPrivateKid extends CallableArrayGuardDad
{
    // @mago-expect analysis:unused-method
    private function resolve(string $langcode): string
    {
        return $langcode;
    }
}

abstract class CallableArrayGuardBase
{
    /**
     * @throws LogicException
     */
    public function resolveField(mixed ...$arguments): mixed
    {
        if (!method_exists($this, 'resolve')) {
            throw new LogicException('Missing resolve().');
        }

        return call_user_func_array([$this, 'resolve'], $arguments);
    }

    /**
     * @throws LogicException
     */
    public function shapeField(): mixed
    {
        if (!method_exists($this, 'shape')) {
            throw new LogicException('Missing shape().');
        }

        return Closure::fromCallable([$this, 'shape'])();
    }
}

final class CallableArrayGuardChild extends CallableArrayGuardBase
{
    public function __construct(
        protected string $fallback,
    ) {}

    protected function resolve(string $langcode): string
    {
        return $langcode . $this->fallback;
    }

    protected function shape(): string
    {
        return 'shaped';
    }
}
