<?php

declare(strict_types=1);

final class HtmlDescriptionChar
{
    /**
     * @var int <p>
     * The code point.
     * </p>
     */
    public int $code = 1;

    /**
     * @return int <p>
     * The code point.
     * </p>
     */
    public function code(): int
    {
        return $this->code;
    }

    /**
     * @return HtmlDescriptionChar <p>
     * A copy.
     * </p>
     */
    public function copy(): HtmlDescriptionChar
    {
        return clone $this;
    }
}
