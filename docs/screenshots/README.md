# Runroost testing screenshots

These captures show the app during desktop testing. The older builds display installed apps below the drop area. The released build has a separate **Apps** tab.

## Browse and drag and drop

| Drag from Files | Choose an AppImage |
| --- | --- |
| ![Dragging an AppImage from Nautilus into Runroost](testing/drag-and-drop.png) | ![The file picker with the AppImages filter selected](testing/file-picker.png) |

| Install complete | Invalid file |
| --- | --- |
| ![Capy installed through Runroost](testing/light-installed.png) | ![Runroost explains why a test file cannot be opened as an AppImage](testing/invalid-appimage.png) |

## Install and uninstall in dark mode

| Drop area | App preview | Installed app |
| --- | --- | --- |
| ![The Runroost drop area in dark mode](testing/dark-start.png) | ![Capy preview before installing](testing/dark-preview.png) | ![Capy listed after installation](testing/dark-installed.png) |

| Confirm uninstall | App removed |
| --- | --- |
| ![Confirmation before uninstalling Capy](testing/dark-uninstall.png) | ![Runroost confirms that Capy was removed](testing/dark-removed.png) |

## AppImages installed outside Runroost

| Duplicate install warning | Files that will move to Trash | App removed from the list |
| --- | --- | --- |
| ![Preview warns about an existing copy and offers Install Anyway](testing/duplicate.png) | ![Uninstall confirmation lists the AppImage and two menu entries](testing/trash-confirmation.png) | ![The Apps tab after the test app was moved to Trash](testing/after-trash.png) |

## Install Runroost from its own AppImage

| First launch | After installing |
| --- | --- |
| ![Runroost offers to add itself to the app menu](testing/self-install.png) | ![Runroost appears in its own Apps tab after installation](testing/self-installed.png) |
