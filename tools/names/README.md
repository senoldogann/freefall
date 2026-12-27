How `ios/Reflex/Tests/ReflexTests/Resources/names.tsv` was made, in an empty folder with these files:

    mkdir data && curl -sL https://raw.githubusercontent.com/sigpwned/popular-names-by-country-dataset/main/common-forenames-by-country.csv -o data/forenames.csv
    python3 make.py
    swiftc -parse-as-library -swift-version 5 -O hear.swift -o hear && ls clips/*.wav | xargs -P 4 -n 40 ./hear > heard.tsv
    python3 fixture.py names.tsv

It takes the Turkish voice "Yelda (Enhanced)" and one voice of each language, from the settings of macOS.
