<?php

declare(strict_types=1);

namespace UseImportNamespace\Constants {
    const ANSWER = 42;
}

namespace UseImportNamespace\Functions {
    function answer(): int
    {
        return 42;
    }
}

namespace UseImportNamespace\App {
    use UseImportNamespace\Constants;
    use UseImportNamespace\Functions;
    // @mago-expect analysis:non-existent-use-import
    use UseImportNamespace\Missing;

    function use_import_of_namespace_with_functions_or_constants(): int
    {
        return Constants\ANSWER + Functions\answer();
    }
}
