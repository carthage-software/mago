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
