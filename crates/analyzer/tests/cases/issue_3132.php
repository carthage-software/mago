<?php

declare(strict_types=1);

final class Issue3132Child extends Issue3132Base
{
    protected function resolve(string $langcode): string
    {
        return $this->format($langcode);
    }

    private function format(string $langcode): string
    {
        return $langcode;
    }

    protected function label(): string
    {
        return 'label';
    }

    protected static function build(): string
    {
        return 'build';
    }

    // @mago-expect analysis:unused-method
    protected function nested(): void
    {
    }

    // @mago-expect analysis:unused-method
    protected function unused(): void
    {
    }
}
