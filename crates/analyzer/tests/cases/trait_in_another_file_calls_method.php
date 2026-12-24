<?php

declare(strict_types=1);

final class OtherFileSlugUser
{
    use OtherFileSlugs;

    private function slug(string $value): string
    {
        return strtolower($value);
    }

    // @mago-expect analysis:unused-method
    private function unused(): void
    {
    }
}
