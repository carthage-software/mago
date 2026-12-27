<?php

declare(strict_types=1);

/**
 * @psalm-type Generator = Generator<int>
 * @mago-expect analysis:invalid-generator-return-type
 * @mago-expect analysis:excess-template-parameter
 */
class LineDecoder
{
    /**
     * @return Generator
     */
    public function decodeLine(): \Generator
    {
        yield [];
    }
}
